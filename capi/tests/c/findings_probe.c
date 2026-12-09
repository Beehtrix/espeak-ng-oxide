/* Scenarios for tests/findings.rs.  The expectations there are this program's
 * output when linked against the reference C library. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include <espeak-ng/espeak_ng.h>
#include <espeak-ng/speak_lib.h>

static long total = 0;

static int on_synth(short *wav, int n, espeak_EVENT *e) {
	if (wav)
		total += n;
	for (; e && e->type != espeakEVENT_LIST_TERMINATED; e++) {
		if (e->type == espeakEVENT_SAMPLERATE)
			continue;
		printf("ev %d pos=%d len=%d sample=%d ", (int)e->type, e->text_position, e->length, e->sample);
		if (e->type == espeakEVENT_MARK || e->type == espeakEVENT_PLAY)
			printf("name=%s\n", e->id.name ? e->id.name : "(null)");
		else
			printf("num=%d\n", e->id.number);
	}
	return 0;
}

static void voice(const char *name) {
	espeak_ERROR r = espeak_SetVoiceByName(name);
	espeak_VOICE *v = espeak_GetCurrentVoice();
	if (!v) {
		printf("set %s=%d voice=(null)\n", name, (int)r);
		return;
	}
	printf("set %s=%d id=%s name=%s langs=", name, (int)r, v->identifier, v->name);
	for (const char *l = v->languages; l && *l; l += strlen(l + 1) + 2)
		printf("%d:%s,", (unsigned char)l[0], l + 1);
	if (strchr(name, '+'))
		printf(" gender=%d", v->gender);
	printf("\n");
}

static uint32_t next_utf8(const unsigned char **p) {
	uint32_t c = *(*p)++;
	int n = c >= 0xf0 ? 3 : c >= 0xe0 ? 2 : c >= 0xc0 ? 1 : 0;
	if (n)
		c &= 0x3f >> n;
	while (n--)
		c = (c << 6) | (*(*p)++ & 0x3f);
	return c;
}

static void change(const char *what) {
	if (!strncmp(what, "param:", 6))
		espeak_SetParameter((espeak_PARAMETER)atoi(what + 6), atoi(strrchr(what, ':') + 1), 0);
	else if (!strncmp(what, "file:", 5))
		espeak_SetVoiceByFile(what + 5);
	else
		espeak_SetVoiceByName(what);
}

/* gender <voice|file:path>... : the reported gender at the start and after each change */
static void genders(int n, char **changes) {
	printf("gender=%d\n", espeak_GetCurrentVoice()->gender);
	for (int i = 0; i < n; i++) {
		change(changes[i]);
		printf("gender=%d\n", espeak_GetCurrentVoice()->gender);
	}
}

/* ttp <voice> <textmode> <phonememode> <text> [<switch-after> <change>]
 * For the wide modes the UTF-8 argument is converted first; offsets are in code units. */
static void ttp(int argc, char **argv) {
	static wchar_t wide[4000];
	static uint16_t u16[4000];
	espeak_SetVoiceByName(argv[0]);
	int textmode = atoi(argv[1]);
	const char *base = argv[3];
	size_t unit = 1;
	if ((textmode & 7) == espeakCHARS_WCHAR || (textmode & 7) == espeakCHARS_16BIT) {
		const unsigned char *p = (const unsigned char *)argv[3];
		int i = 0;
		while (*p && i < 3998) {
			uint32_t c = next_utf8(&p);
			wide[i] = c;
			if (c > 0xffff && (textmode & 7) == espeakCHARS_16BIT) {
				u16[i++] = 0xd800 + ((c - 0x10000) >> 10);
				c = 0xdc00 + (c & 0x3ff);
			}
			u16[i++] = c;
		}
		wide[i] = 0;
		u16[i] = 0;
		base = (textmode & 7) == espeakCHARS_WCHAR ? (const char *)wide : (const char *)u16;
		unit = (textmode & 7) == espeakCHARS_WCHAR ? sizeof(wchar_t) : 2;
	}
	const void *p = base;
	for (int i = 0; p && i < 40; i++) {
		int term = -1;
		const char *s = espeak_TextToPhonemesWithTerminator(&p, textmode, atoi(argv[2]), &term);
		printf("[%s] term=%x next=%ld\n", s ? s : "(null)", term,
		       p ? (long)(((const char *)p - base) / (long)unit) : -1L);
		if (argc > 5 && i + 1 == atoi(argv[4]))
			change(argv[5]);
	}
}

static void phonemes_of(const char *text) {
	const void *p = text;
	while (p)
		printf("[%s]", espeak_TextToPhonemes(&p, espeakCHARS_UTF8, 0));
	printf("\n");
}

/* switched <voice> <text> <synth-flags>... : TextToPhonemes at the start and after each Synth */
static void switched(int n, char **argv) {
	espeak_SetSynthCallback(NULL);
	espeak_SetVoiceByName(argv[0]);
	phonemes_of(argv[1]);
	for (int i = 2; i < n; i++) {
		espeak_Synth("a", 2, 0, POS_CHARACTER, 0, strtoul(argv[i], NULL, 0), NULL, NULL);
		espeak_Synchronize();
		phonemes_of(argv[1]);
	}
}

/* synth <voice> <flags> <position> <type> <text> */
static void synth(char **argv) {
	espeak_SetVoiceByName(argv[0]);
	espeak_Synth(argv[4], strlen(argv[4]) + 1, atoi(argv[2]), (espeak_POSITION_TYPE)atoi(argv[3]), 0,
	             strtoul(argv[1], NULL, 0), NULL, NULL);
	espeak_Synchronize();
	printf("samples=%ld\n", total);
}

/* mark <voice> <flags> <mark> <text> */
static void mark(char **argv) {
	espeak_SetVoiceByName(argv[0]);
	espeak_ERROR r = espeak_Synth_Mark(argv[3], strlen(argv[3]) + 1, argv[2], 0, strtoul(argv[1], NULL, 0), NULL, NULL);
	espeak_Synchronize();
	printf("result=%d samples=%ld\n", (int)r, total);
}

/* compile <voice> <source-prefix|-> <dictionary|-> */
static void compile(char **argv) {
	espeak_SetVoiceByName(argv[0]);
	const char *source = strcmp(argv[1], "-") ? argv[1] : NULL;
	const char *name = strcmp(argv[2], "-") ? argv[2] : NULL;
	printf("status=%x\n", (unsigned)espeak_ng_CompileDictionary(source, name, NULL, 0, NULL));
}

/* traceabort <voice> <text> : trace to stderr, then die without exit handlers */
static void traceabort(char **argv) {
	espeak_SetVoiceByName(argv[0]);
	espeak_SetPhonemeTrace(1, NULL);
	espeak_Synth(argv[1], strlen(argv[1]) + 1, 0, POS_CHARACTER, 0, espeakCHARS_UTF8, NULL, NULL);
	abort();
}

/* info - : the data path that espeak_Info reports */
static void info(void) {
	const char *path = NULL;
	espeak_Info(&path);
	printf("%s\n", path);
}

/* props <name|-> <lang|-> <gender> <age> <variant> [identifier] : status, then the voice selected */
static void props(int argc, char **argv) {
	espeak_VOICE spec;
	memset(&spec, 0, sizeof spec);
	spec.name = strcmp(argv[0], "-") ? argv[0] : NULL;
	spec.identifier = argc > 5 ? argv[5] : NULL;
	spec.languages = strcmp(argv[1], "-") ? argv[1] : NULL;
	spec.gender = (unsigned char)atoi(argv[2]);
	spec.age = (unsigned char)atoi(argv[3]);
	spec.variant = (unsigned char)atoi(argv[4]);
	int status = (int)espeak_SetVoiceByProperties(&spec);
	espeak_VOICE *cur = espeak_GetCurrentVoice();
	if (status || !cur)
		printf("status=%d\n", status);
	else
		printf("status=0 %s|%s|%d|%d\n", cur->name, cur->identifier, cur->gender, cur->age);
}

int main(int argc, char **argv) {
	if (argc < 3 || espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 0, getenv("ESPEAK_DATA_PATH"), 0) < 0)
		return 2;
	espeak_SetSynthCallback(on_synth);
	if (!strcmp(argv[1], "voice"))
		for (int i = 2; i < argc; i++)
			voice(argv[i]);
	else if (!strcmp(argv[1], "gender"))
		genders(argc - 2, argv + 2);
	else if (!strcmp(argv[1], "ttp") && argc >= 6)
		ttp(argc - 2, argv + 2);
	else if (!strcmp(argv[1], "switched") && argc >= 4)
		switched(argc - 2, argv + 2);
	else if (!strcmp(argv[1], "synth") && argc == 7)
		synth(argv + 2);
	else if (!strcmp(argv[1], "mark") && argc == 6)
		mark(argv + 2);
	else if (!strcmp(argv[1], "info"))
		info();
	else if (!strcmp(argv[1], "compile") && argc == 5)
		compile(argv + 2);
	else if (!strcmp(argv[1], "traceabort") && argc == 4)
		traceabort(argv + 2);
	else if (!strcmp(argv[1], "props") && (argc == 7 || argc == 8))
		props(argc - 2, argv + 2);
	else
		return 2;
	espeak_Terminate();
	return 0;
}
