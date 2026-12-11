public final class DefinedInstanceModule {
    private final StringBuilder buffer;

    public DefinedInstanceModule(StringBuilder buffer) {
        this.buffer = buffer;
    }

    public DefinedInstanceModule(RuntimeException failure) {
        throw failure;
    }

    private DefinedInstanceModule() {
        this(new StringBuilder("private"));
    }

    private DefinedInstanceModule(int ignored, DefinedInstanceModule previous) {
        this(previous.buffer);
    }

    public StringBuilder value() {
        return buffer;
    }

    public DefinedInstanceModule append(String suffix) {
        buffer.append(suffix);
        return this;
    }

    public Class<?> objectClass() {
        return getClass();
    }

    public static DefinedInstanceModule create(StringBuilder buffer) {
        return new DefinedInstanceModule(buffer);
    }
}
