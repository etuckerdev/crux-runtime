#include <stdio.h>
#include <stdlib.h>
#include <string.h>

char* test_tool(const char* input) {
    const char* prefix = "{\"output\":";
    const char* suffix = "}";
    char* result = malloc(strlen(prefix) + strlen(input) + strlen(suffix) + 1);
    strcpy(result, prefix);
    strcat(result, input);
    strcat(result, suffix);
    return result;
}