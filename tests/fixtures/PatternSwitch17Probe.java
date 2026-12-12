public class PatternSwitch17Probe {
    enum Flag { RED, GREEN, BLUE }

    static String describe(Flag flag) {
        return switch (flag) {
            case null -> "empty";
            case RED -> "red";
            case Flag f && f == Flag.GREEN -> "green";
            case Flag f -> f.name();
        };
    }

    public static void main(String[] args) {
        System.out.println(describe(null));
        for (Flag flag : Flag.values()) System.out.println(describe(flag));
    }
}
