public class CharacterCodePointArrayProbe {
    private static final char[] UNITS = {'a', '\ud83d', '\ude00', '\ud800', 'b', '\udc00'};

    public static void main(String[] args) {
        for (int index = -1; index <= UNITS.length; index++) {
            final int start = index;
            run("at/" + index, () -> Character.codePointAt(UNITS, start));
            for (int limit : new int[] {2, 3, 7}) {
                run("at/" + index + "/" + limit, () -> Character.codePointAt(UNITS, start, limit));
            }
        }
        run("at/null", () -> Character.codePointAt((char[]) null, 0));
        run("at/null/short", () -> Character.codePointAt(null, 1, 1));
        run("at/null/long", () -> Character.codePointAt(null, 1, 2));
        run("at/null/negative-index", () -> Character.codePointAt(null, -1, 0));
        run("at/null/negative-limit", () -> Character.codePointAt(null, -2, -1));
        for (int offset : new int[] {-1, 0, 1, 2, UNITS.length}) {
            for (int count : new int[] {-1, 0, 1, 2, UNITS.length, Integer.MAX_VALUE}) {
                run("count/" + offset + "/" + count, () -> Character.codePointCount(UNITS, offset, count));
            }
        }
        run("count/null", () -> Character.codePointCount((char[]) null, 0, 0));
        run("count/null/invalid", () -> Character.codePointCount((char[]) null, -1, -1));
    }

    private static void run(String name, IntResult call) {
        try {
            System.out.println(name + "=" + Integer.toHexString(call.get()));
        } catch (RuntimeException exception) {
            System.out.println(name + " -> " + exception.getClass().getSimpleName() + ":" + exception.getMessage());
        }
    }

    interface IntResult {
        int get();
    }
}
