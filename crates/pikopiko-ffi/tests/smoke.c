/* C から pikopiko-ffi を呼ぶ試験（tests/c_smoke.rs が組み立てて走らせる）。
 * 引数 1：イベント列バイナリのファイル。 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "pikopiko.h"

#define CHECK(c)                                                          \
    do {                                                                  \
        if (!(c)) {                                                       \
            char e[256];                                                  \
            piko_last_error(e, sizeof e);                                 \
            fprintf(stderr, "FAILED %s:%d: %s (%s)\n", __FILE__, __LINE__, #c, e); \
            return 1;                                                     \
        }                                                                 \
    } while (0)

int main(int argc, char **argv) {
    CHECK(argc == 2);
    FILE *f = fopen(argv[1], "rb");
    CHECK(f);
    unsigned char data[65536];
    size_t len = fread(data, 1, sizeof data, f);
    fclose(f);
    CHECK(len > 0);

    CHECK(piko_version() != NULL);
    CHECK(piko_seq_new(NULL, 0, 44100, "") == NULL);
    CHECK(piko_seq_new(data, 3, 44100, "") == NULL);
    char err[256];
    CHECK(piko_last_error(err, sizeof err) > 0);
    CHECK(piko_seq_new(data, len, 44100, "no-such-synth") == NULL);

    PikoSeq *seq = piko_seq_new(data, len, 44100, "");
    CHECK(seq != NULL);
    CHECK(piko_seq_notify(seq, "finished") == 1);
    CHECK(piko_seq_notify(seq, "bogus") == 0);
    CHECK(piko_seq_command(seq, "nope", 0, 0) == 0);
    CHECK(piko_seq_command(seq, "volume", 0.5, 0) == 1);

    float buf[1024];
    int sounded = 0, notices = 0;
    for (int i = 0; i < 400 && !piko_seq_is_finished(seq); i++) {
        CHECK(piko_seq_render(seq, buf, 512) == 1);
        for (int k = 0; k < 1024; k++) {
            if (buf[k] != 0.0f) sounded = 1;
            CHECK(buf[k] >= -1.0f && buf[k] <= 1.0f);
        }
        char n[128];
        while (piko_seq_poll_notice(seq, n, sizeof n) > 0) {
            if (strstr(n, "finished")) notices++;
        }
    }
    CHECK(sounded);
    CHECK(piko_seq_position(seq) > 0);
    /* 終わったあとの描き出しは無音 */
    CHECK(piko_seq_render(seq, buf, 512) == 1);
    for (int k = 0; k < 1024; k++) CHECK(buf[k] == 0.0f);
    CHECK(piko_seq_is_finished(seq) == 1);
    piko_seq_free(seq);
    piko_seq_free(NULL);
    CHECK(piko_seq_render(NULL, buf, 4) == 0);
    (void)notices;
    printf("ok\n");
    return 0;
}
