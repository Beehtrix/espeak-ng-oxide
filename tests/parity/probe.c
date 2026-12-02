/* Speaks one text through the espeak C API and prints its events and audio hash.
 * argv: lang ssml punct events text
 *   punct:  "-" none, "*" all marks, otherwise the list of marks
 *   events: 0 hidden, 1 printed, 2 printed with phoneme events, 3 printed with the end pause
 *   text:   backslashes doubled by the caller
 */
#include <espeak-ng/speak_lib.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static unsigned samples;
static uint64_t fnv = 1469598103934665603ULL;
static int show;

static void hash_audio(const short *wav, int n) {
	const unsigned char *p = (const unsigned char *)wav;
	for (int i = 0; wav && i < n * 2; i++) {
		fnv ^= p[i];
		fnv *= 1099511628211ULL;
	}
	samples += n;
}

static void print_event(const espeak_EVENT *ev) {
	printf("ev %d %d %d %d %d", ev->type, ev->text_position, ev->length, ev->audio_position, ev->sample);
	if (ev->type == espeakEVENT_MARK || ev->type == espeakEVENT_PLAY)
		printf(" name=%s\n", ev->id.name ? ev->id.name : "(null)");
	else if (ev->type == espeakEVENT_PHONEME)
		printf(" ph=[%.8s]\n", ev->id.string);
	else
		printf(" num=%d\n", ev->id.number);
}

static int on_synth(short *wav, int n, espeak_EVENT *ev) {
	hash_audio(wav, n);
	for (; show && ev->type != espeakEVENT_LIST_TERMINATED; ev++) {
		if (ev->type != espeakEVENT_SAMPLERATE && ev->type != espeakEVENT_MSG_TERMINATED)
			print_event(ev);
	}
	return 0;
}

static char *unescape(const char *s) {
	char *out = malloc(strlen(s) + 1), *o = out;
	for (; *s; s++) {
		if (*s == '\\' && s[1])
			s++;
		*o++ = *s;
	}
	*o = 0;
	return out;
}

static void set_punctuation(const char *marks) {
	if (!strcmp(marks, "-"))
		return;
	if (!strcmp(marks, "*")) {
		espeak_SetParameter(espeakPUNCTUATION, espeakPUNCT_ALL, 0);
		return;
	}
	wchar_t list[100] = {0};
	mbstowcs(list, marks, 99);
	espeak_SetPunctuationList(list);
	espeak_SetParameter(espeakPUNCTUATION, espeakPUNCT_SOME, 0);
}

int main(int argc, char **argv) {
	if (argc != 6)
		return 2;
	setlocale(LC_ALL, "C.UTF-8");
	int events = atoi(argv[4]);
	show = events > 0;
	espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 0, NULL, events == 2 ? espeakINITIALIZE_PHONEME_EVENTS : 0);
	espeak_SetSynthCallback(on_synth);
	if (espeak_SetVoiceByName(argv[1]) != EE_OK)
		return 3;
	unsigned flags = espeakCHARS_UTF8 | (atoi(argv[2]) ? espeakSSML : 0) | (events == 3 ? espeakENDPAUSE : 0);
	set_punctuation(argv[3]);
	char *text = unescape(argv[5]);
	unsigned uid = 0;
	espeak_Synth(text, strlen(text) + 1, 0, POS_CHARACTER, 0, flags, &uid, NULL);
	espeak_Synchronize();
	printf("samples=%u fnv=%016llx\n", samples, (unsigned long long)fnv);
	return 0;
}
