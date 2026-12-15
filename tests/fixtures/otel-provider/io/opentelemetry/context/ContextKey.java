package io.opentelemetry.context;

// Deliberately distinguish the application's API from the bundled provider.
public interface ContextKey<T> {
    Object MARKER = Companion.initialize();

    static <T> ContextKey<T> named(String name) {
        return new AppKey<T>(name);
    }
}

final class AppKey<T> implements ContextKey<T> {
    private final String name;
    AppKey(String name) { this.name = name; }
    public String toString() { return "application:" + name; }
}
