public class SyntheticClassProbe {
    static class Member {}
    interface Observer { void update(); }

    public static void main(String[] args) {
        class Local {}
        Observer lambda = () -> {};
        Observer reference = SyntheticClassProbe::noop;
        Observer anonymous = new Observer() {
            public void update() {}
        };
        for (Class<?> type : new Class<?>[] {
                SyntheticClassProbe.class, Member.class, Observer.class, Local.class,
                anonymous.getClass(), lambda.getClass(), reference.getClass(),
                int.class, String.class, String[].class, int[][].class }) {
            System.out.println(type.isSynthetic());
        }
    }

    static void noop() {}
}
