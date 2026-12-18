import optional.Token;

public final class TypeSwitchLinkageProbe {
    static int calls;

    static Object evaluate(Object value) {
        calls++;
        return value;
    }

    static String describe(Object value) {
        return switch (evaluate(value)) {
            case null -> "null";
            case String s -> "string " + s;
            case Token t -> "token";
            default -> "other";
        };
    }

    static String secondSite(Object value) {
        return switch (evaluate(value)) {
            case null -> "second null";
            case String s -> "second string " + s;
            case Token t -> "second token";
            default -> "second other";
        };
    }

    static String arrays(Object value) {
        return switch (evaluate(value)) {
            case null -> "null array";
            case Token[][] t -> "tokens";
            default -> "other array";
        };
    }

    static void report(LinkageError error) {
        System.out.println(error);
        System.out.println(error.getCause());
    }

    public static void main(String[] args) {
        System.out.println("started");
        if (args.length > 0) {
            for (Object input : new Object[]{"hello", null, 42}) {
                try { System.out.println(describe(input)); }
                catch (LinkageError error) { report(error); }
                try { System.out.println(secondSite(input)); }
                catch (LinkageError error) { report(error); }
                try { System.out.println(arrays(input)); }
                catch (LinkageError error) { report(error); }
            }
        }
        System.out.println("calls " + calls);
    }
}
