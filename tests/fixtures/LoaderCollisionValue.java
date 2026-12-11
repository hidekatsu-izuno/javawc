public final class LoaderCollisionValue {
    public static LoaderCollisionValue stored = new LoaderCollisionValue();
    private static int counter;

    public static int next() {
        return ++counter;
    }

    public static LoaderCollisionValue value() {
        return stored;
    }
}
