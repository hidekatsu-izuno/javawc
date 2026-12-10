public class OptionalMergeProbe {
    public static void main(String[] args) {
        System.out.println("before");
        for (boolean left : new boolean[]{true, false}) {
            try {
                System.out.println(OptionalBranch.pick(left));
            } catch (NoClassDefFoundError error) {
                System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage() + ":" +
                    (error.getCause() == null ? null : error.getCause().getClass().getSimpleName() + ":" +
                    error.getCause().getMessage()));
            }
        }
        System.out.println("after");
    }
}
class OptionalBase {}
class OptionalLeft extends OptionalBase {}
class OptionalRight extends OptionalBase {}
class OptionalBranch {
    static OptionalLeft left() { return null; }
    static OptionalRight right() { return null; }
    static String value(OptionalBase parameter) { return parameter == null ? "null" : "value"; }
    static String pick(boolean flag) { return value(flag ? left() : right()); }
}
