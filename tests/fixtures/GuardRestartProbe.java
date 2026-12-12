public class GuardRestartProbe {
    static int calls;
    static boolean matches(int value, int expected) {
        if (calls++ != expected) throw new AssertionError("guard order");
        return value == expected;
    }

    static int select(Object value) {
        return switch (value) {
            case null -> -1;
            case String text -> text.length();
            // GENERATED_GUARDS
            case Integer number -> -2;
            case Long number when number < 0 -> -3;
            case Long number -> -4;
            default -> -5;
        };
    }

    static int acrossGroups(Object value) {
        return switch (value) {
            // ALTERNATING_GUARDS
            case String text -> -1;
            case Integer n when n == 66 -> 66;
            case Integer n -> -2;
            default -> -3;
        };
    }

    public static void main(String[] args) {
        for (Object value : new Object[] {null, "x", 0, 1, 125, 126, 127, 128, 129, 139, 140, -1L, 1L, false}) {
            calls = 0;
            System.out.println(select(value) + " " + calls);
        }
        for (Object value : new Object[] {0, 63, 64, 65, 66, 67, 1L, "other"}) {
            calls = 0;
            System.out.println(acrossGroups(value) + " " + calls);
        }
    }
}
