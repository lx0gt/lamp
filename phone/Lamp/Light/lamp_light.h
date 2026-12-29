// The light engine (crates/lamp-light/src/c.rs). Every call is safe from any thread.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct Lamp Lamp;

Lamp *lamp_new(void);
void lamp_free(Lamp *lamp);
bool lamp_room(const Lamp *lamp, const char *json);
bool lamp_look(const Lamp *lamp, const char *json, float early);
bool lamp_song(const Lamp *lamp, const char *json, bool fresh);
bool lamp_sound(const Lamp *lamp, const float *samples, size_t count, float rate, float at);
bool lamp_heard(const Lamp *lamp, const char *json);
bool lamp_mic(const Lamp *lamp, const float *samples, size_t count, float rate, float at);
void lamp_clock(const Lamp *lamp, float t, bool playing);
void lamp_point(const Lamp *lamp, int32_t id);
size_t lamp_lit(const Lamp *lamp, float *out, size_t lamps);
char *lamp_facts(const Lamp *lamp);
void lamp_text_free(char *text);
size_t lamp_keep(const Lamp *lamp, uint8_t *out, size_t room);
bool lamp_remember(const Lamp *lamp, const uint8_t *bytes, size_t count);
void lamp_open(const Lamp *lamp, const char *ip, uint16_t port, const char *who, const char *key, const char *area);
void lamp_close(const Lamp *lamp);
int32_t lamp_line(const Lamp *lamp);
