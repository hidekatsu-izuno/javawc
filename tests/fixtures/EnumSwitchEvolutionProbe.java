import optional.Color;

public class EnumSwitchEvolutionProbe {
    enum Other { RED, BLUE }
    static int guards;

    private static boolean accept(Other value) {
        guards++;
        return value == Other.BLUE;
    }

    static String describe(Object value) {
        return switch (value) {
            case null -> "null";
            case Other o when accept(o) -> "other blue";
            case Color.RED -> "red";
            case Color.BLUE -> "blue";
            case Other.RED -> "other red";
            case String s -> "string " + s;
            default -> "other";
        };
    }

    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 2; i++) {
            for (Object value : new Object[]{null, "ok", Other.RED, Other.BLUE, 42}) {
                try {
                    System.out.println(describe(value));
                } catch (NoClassDefFoundError error) {
                    System.out.println("missing " + error.getMessage());
                    System.out.println(error.getCause());
                }
            }
        }
        System.out.println("guards " + guards);
        if (args.length != 0) {
            for (Object color : Class.forName("optional.Color").getEnumConstants()) {
                System.out.println(describe(color));
            }
        }
    }
}
