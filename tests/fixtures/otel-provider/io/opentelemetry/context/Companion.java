package io.opentelemetry.context;

// Shares the package and JAR but must remain visible with both providers.
public final class Companion {
    public static int initializations;
    static Object initialize() {
        initializations++;
        return new Object();
    }
}
