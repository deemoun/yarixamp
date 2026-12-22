#include <Security/Security.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int enabled(SecTaskRef task, CFStringRef key) {
    CFTypeRef value = SecTaskCopyValueForEntitlement(task, key, NULL);
    int result = value == kCFBooleanTrue;
    if (value) CFRelease(value);
    return result;
}

int main(int argc, char **argv) {
    SecTaskRef task = SecTaskCreateFromSelf(NULL);
    if (argc < 3 || !task || !getenv("APP_SANDBOX_CONTAINER_ID") ||
        !enabled(task, CFSTR("com.apple.security.app-sandbox")) ||
        enabled(task, CFSTR("com.apple.security.network.client")) != NETWORK ||
        enabled(task, CFSTR("com.apple.security.network.server")) != NETWORK ||
        strcmp(argv[1], NETWORK ? "1" : "0") != 0) {
        fputs("Invalid plug-in sandbox configuration\n", stderr);
        return 126;
    }
    CFRelease(task);
    execv(argv[2], argv + 2);
    perror("Cannot execute sandboxed plug-in");
    return 126;
}
