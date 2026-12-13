// SPDX-License-Identifier: MIT
#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <stdbool.h>
#define APP "OpenASHA Native"
#define VERSION "0.2.3"
#define UPGRADE "{F06AF8FD-80D5-4F4E-B05C-B8F058FB816E}"
#define PRODUCT "{6F6F8C51-06BB-4D0C-ABC2-331D4363040B}"
void table(const char *name);
void row(const char *format, ...);
void wizard(void);
void fail(const char *message);
