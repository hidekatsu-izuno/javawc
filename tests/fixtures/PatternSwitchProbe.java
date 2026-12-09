public final class PatternSwitchProbe {
    sealed interface Token permits Named, Flag, Done {}
    record Named(String text) implements Token {}
    enum Flag implements Token { RED, BLUE, GREEN }
    record Done() implements Token {}
    record Unreadable(String value) {
        @Override
        public String value() {
            throw new IllegalStateException("could not read component");
        }
    }
    static String describe(Token value) {
        return switch (value) {
            case null -> "null";
            case Named(String name) when name.length() > 2 -> name;
            case Named named -> "short:" + named.text();
            case Flag.RED -> "red";
            case Flag flag when flag == Flag.BLUE -> "blue";
            case Flag flag -> "flag:" + flag.name();
            case Done ignored -> "done";
        };
    }
    static String enumName(Flag value) {
        return switch (value) {
            case null -> "null";
            case RED -> "red";
            case Flag f when f == Flag.GREEN -> "green";
            case Flag any -> "enum:" + any.name();
        };
    }
    static String nested(Object obj) {
        return switch (obj) {
            case Object[] array -> "array:" + array.length;
            case String text when text.isEmpty() -> "empty";
            case String text -> text;
            case null -> "null";
            default -> "other";
        };
    }
    static String numeric(Integer value) {
        return switch (value) {
            case null -> "null";
            case 3, 5 -> "constant";
            case Integer i -> "integer:" + i;
        };
    }
    static String read(Unreadable record) {
        return switch (record) {
            case Unreadable(String text) -> text;
            case Unreadable ignored -> "no text";
        };
    }
    public static void main(String[] args) {
        for (Token value : new Token[] {null, new Named("y"), new Named("hello"), Flag.RED, Flag.BLUE, Flag.GREEN, new Done()}) {
            System.out.println(describe(value));
        }
        System.out.println(enumName(Flag.BLUE));
        System.out.println(enumName(Flag.GREEN));
        System.out.println(enumName(null));
        System.out.println(nested(new String[] {"x"}));
        System.out.println(nested(""));
        System.out.println(nested(1));
        System.out.println(numeric(3));
        System.out.println(numeric(2));
        try {
            read(new Unreadable("unused"));
            throw new AssertionError();
        } catch (MatchException expected) {
            System.out.println(expected.getCause().getMessage());
        }
    }
}
