public final class LegacySubroutineProbe {
    public static void main(String[] args) {
        System.out.println(LegacyFinally.shared(1) + " " + LegacyFinally.counter);
        System.out.println(LegacyFinally.shared(0) + " " + LegacyFinally.counter);
        try {
            LegacyFinally.shared(-1);
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getName() + " " + LegacyFinally.counter);
        }
        LegacyFinally.nested();
        System.out.println("nested " + LegacyFinally.counter);
        LegacyFinally.repeat(3);
        System.out.println("repeat " + LegacyFinally.counter);
        LegacyFinally.escape();
        System.out.println("escape " + LegacyFinally.counter);
        LegacyFinally.retry();
        System.out.println("retry " + LegacyFinally.counter);
        System.out.println("branch " + LegacyFinally.branch(0) + " " + LegacyFinally.branch(1));
    }
}
