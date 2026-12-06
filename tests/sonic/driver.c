#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "sonic.h"

int main(int argc, char **argv)
{
	if (argc != 5) {
		fprintf(stderr, "usage: driver RATE SPEED PITCH QUALITY < raw.s16le > raw.s16le\n");
		return 2;
	}
	int rate = atoi(argv[1]);
	float speed = (float)atof(argv[2]);
	float pitch = (float)atof(argv[3]);
	int quality = atoi(argv[4]);

	size_t cap = 1 << 20, len = 0;
	short *in = malloc(cap * sizeof(short));
	size_t got;
	while (in && (got = fread(in + len, sizeof(short), cap - len, stdin)) > 0) {
		len += got;
		if (len == cap) {
			cap *= 2;
			in = realloc(in, cap * sizeof(short));
		}
	}
	if (!in || ferror(stdin))
		return 1;

	sonicStream s = sonicCreateStream(rate, 1);
	if (!s)
		return 1;
	sonicSetSpeed(s, speed);
	sonicSetPitch(s, pitch);
	sonicSetQuality(s, quality);
	if (!sonicWriteShortToStream(s, in, (int)len))
		return 1;
	if (!sonicFlushStream(s))
		return 1;

	short buf[4096];
	int n;
	int status = 0;
	while (!status && (n = sonicReadShortFromStream(s, buf, 4096)) > 0)
		status = fwrite(buf, sizeof(short), (size_t)n, stdout) != (size_t)n;
	if (fflush(stdout) != 0)
		status = 1;
	sonicDestroyStream(s);
	free(in);
	return status;
}
