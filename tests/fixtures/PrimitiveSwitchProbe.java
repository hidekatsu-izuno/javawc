public class PrimitiveSwitchProbe {
    public static int integral(long value) {
        return switch (value) {
            case 1L -> 1;
            case int i when i > 0 -> 2;
            case byte b -> 3;
            case long l -> 4;
        };
    }

    static int narrowMismatches() {
        int errors = 0;
        for (int i = 0; i <= Character.MAX_VALUE; i++) {
            char c = (char) i;
            short s = (short) i;
            byte b = (byte) i;
            int fromByte = switch (b) {
                case char value -> value;
                default -> Integer.MIN_VALUE;
            };
            int fromShort = switch (s) {
                case char value -> value;
                default -> Integer.MIN_VALUE;
            };
            int toByte = switch (c) {
                case byte value -> value;
                default -> Integer.MIN_VALUE;
            };
            int toShort = switch (c) {
                case short value -> value;
                default -> Integer.MIN_VALUE;
            };
            if (fromByte != (b >= 0 ? b : Integer.MIN_VALUE)) errors++;
            if (fromShort != (s >= 0 ? s : Integer.MIN_VALUE)) errors++;
            if (toByte != (i <= Byte.MAX_VALUE ? i : Integer.MIN_VALUE)) errors++;
            if (toShort != (i <= Short.MAX_VALUE ? i : Integer.MIN_VALUE)) errors++;
        }
        return errors;
    }

    static int longToFloat(long value) {
        return switch (value) {
            case float f -> 1;
            default -> 2;
        };
    }

    static int longToDouble(long value) {
        return switch (value) {
            case double d -> 1;
            default -> 2;
        };
    }

    static int floating(double value) {
        return switch (value) {
            case 1.5 -> 1;
            case int i -> 2;
            case float f -> 3;
            default -> 4;
        };
    }

    static int floatingConstants(double value) {
        return switch (value) {
            case Double.NaN -> 1;
            case -0.0 -> 2;
            case 0.0 -> 3;
            default -> 4;
        };
    }

    static int broadReference(Object value) {
        return switch (value) {
            case null -> 0;
            case long l -> 1;
            case double d -> 2;
            case boolean flag -> 3;
            case String text when text.isEmpty() -> 4;
            case String text -> 5;
            default -> 6;
        };
    }

    static int boxed(Integer value) {
        return switch (value) {
            case null -> 0;
            case float f when f > 0 -> 1;
            case float f -> 2;
            case double d -> 3;
        };
    }

    static int booleanSwitch(boolean value) {
        return switch (value) {
            case true -> 1;
            case boolean flag -> 2;
        };
    }

    static int boxedBoolean(Boolean value) {
        return switch (value) {
            case null -> 0;
            case false -> 1;
            case boolean flag -> 2;
        };
    }

    static boolean intInstance(double value) {
        return value instanceof int;
    }

    static boolean longInstance(double value) {
        return value instanceof long;
    }

    static boolean floatIntInstance(float value) {
        return value instanceof int;
    }

    record Point(double x) {}

    static int recordPattern(Object value) {
        return switch (value) {
            case Point(int i) -> 1;
            case Point(double d) -> 2;
            default -> 3;
        };
    }

    private static void show(String name, int... values) {
        System.out.print(name);
        for (int value : values) {
            System.out.print(' ');
            System.out.print(value);
        }
        System.out.println();
    }

    public static void main(String[] args) {
        show("narrow-mismatches", narrowMismatches());
        show("long", integral(1), integral(127), integral(-128), integral(-129), integral(1L << 32));
        show("long-to-float", longToFloat(1L << 24), longToFloat((1L << 24) + 1),
                longToFloat(Long.MIN_VALUE), longToFloat(Long.MAX_VALUE));
        show("long-to-double", longToDouble(1L << 53), longToDouble((1L << 53) + 1),
                longToDouble(Long.MIN_VALUE), longToDouble(Long.MAX_VALUE));
        show("double", floating(1.5), floating(2), floating(-0.0), floating(0.0), floating(0.1),
                floating(Double.POSITIVE_INFINITY), floating(Double.NEGATIVE_INFINITY), floating(Double.NaN));
        show("double-constants", floatingConstants(Double.NaN), floatingConstants(-0.0),
                floatingConstants(0.0), floatingConstants(Double.NEGATIVE_INFINITY));
        show("broad", broadReference(null), broadReference(7L), broadReference(7.0),
                broadReference(false), broadReference(""), broadReference("other"), broadReference(7));
        show("boxed", boxed(null), boxed(7), boxed(-7), boxed((1 << 24) + 1), boxed(Integer.MAX_VALUE));
        show("boolean", booleanSwitch(true), booleanSwitch(false), boxedBoolean(null),
                boxedBoolean(false), boxedBoolean(true));
        System.out.println("instance " + intInstance(-0.0) + " " + intInstance(0.0) + " "
                + intInstance(2147483647d) + " " + intInstance(0x1p31) + " "
                + longInstance(-0x1p63) + " " + longInstance(0x1p63) + " " + floatIntInstance(0x1p31f));
        show("record", recordPattern(new Point(1)), recordPattern(new Point(-0.0)), recordPattern("other"));
    }
}
