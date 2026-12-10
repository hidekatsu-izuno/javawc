import java.util.Iterator;
import java.util.Scanner;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

public final class ScannerProbe {
    private static void failure(String operation, Runnable call) {
        try {
            call.run();
            throw new AssertionError("Unexpected success in " + operation);
        } catch (RuntimeException error) {
            System.out.println(operation + "|" + error.getClass().getName() + "|" + error.getMessage());
        }
    }

    private static String tokens(Scanner scanner) {
        StringBuilder values = new StringBuilder();
        Iterator<String> iterator = scanner;
        while (iterator.hasNext()) {
            values.append('[').append(iterator.next()).append(']');
        }
        return values.toString();
    }

    private static String units(String text) {
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            if (i != 0) {
                result.append(',');
            }
            result.append(Integer.toHexString(text.charAt(i)));
        }
        return result.toString();
    }

    public static void main(String[] args) {
        try (Scanner lines = new Scanner("\r\nalpha\n\rbravo\r\ncharlie\u0085delta\u2028echo\u2029zulu")) {
            while (lines.hasNextLine()) {
                System.out.println("line|" + lines.hasNextLine() + "|[" + lines.nextLine() + "]");
            }
            failure("exhausted-line", () -> lines.nextLine());
        }
        try (Scanner trailing = new Scanner("first\n")) {
            System.out.println("trailing|" + trailing.nextLine() + "|" + trailing.hasNextLine());
        }
        try (Scanner blank = new Scanner("")) {
            System.out.println("blank|" + blank.hasNextLine() + "|" + blank.hasNext());
            failure("empty-token", () -> blank.next());
        }
        failure("null-source", () -> new Scanner((String) null));

        Scanner mixed = new Scanner("a b\r\nc");
        System.out.println("mixed|" + mixed.next() + "|[" + mixed.nextLine() + "]|" + mixed.next());
        Scanner whitespace = new Scanner(" \talpha\u2003beta\u00a0gamma\u001cdelta\n");
        Pattern defaults = whitespace.delimiter();
        System.out.println("defaults|" + defaults.pattern() + "|" + (defaults == mixed.delimiter()));
        System.out.println("whitespace|" + tokens(whitespace));

        Pattern separators = Pattern.compile("::|,");
        Scanner custom = new Scanner("::first,,second::third,").useDelimiter(separators);
        System.out.println("delimiter-identity|" + (custom.delimiter() == separators));
        System.out.println("custom|" + tokens(custom));
        System.out.println("zero-width|" + tokens(new Scanner("ABC").useDelimiter("")));
        Scanner surrogate = new Scanner("A\ud83d\ude00B").useDelimiter("");
        System.out.println("surrogate-first|" + surrogate.next() + "|" + surrogate.hasNext());
        try {
            System.out.println("surrogate-tail|" + units(surrogate.next()) + "|"
                    + units(surrogate.next()) + "|" + surrogate.next());
        } catch (java.util.InputMismatchException error) {
            System.out.println("surrogate-tail|" + error.getClass().getName() + "|"
                    + units(surrogate.nextLine()));
        }
        System.out.println("lookbehind|" + tokens(new Scanner("a:b::c").useDelimiter("(?<=:)")));

        Scanner partial = new Scanner("solo, rest").useDelimiter(",");
        System.out.println("reset|" + partial.next() + "|" + (partial.reset() == partial)
                + "|" + (partial.delimiter() == defaults) + "|" + partial.next());
        Scanner onlySeparators = new Scanner(" \n\t");
        System.out.println("only-separators|" + onlySeparators.hasNext() + "|" + onlySeparators.hasNextLine());
        failure("end-after-skip", () -> onlySeparators.next());
        System.out.println("after-skip|" + onlySeparators.hasNextLine());

        Scanner nullDelimiter = new Scanner("data\ntail");
        nullDelimiter.useDelimiter((Pattern) null);
        System.out.println("null-delimiter|" + (nullDelimiter.delimiter() == null)
                + "|" + nullDelimiter.nextLine());
        failure("null-token-pattern", () -> nullDelimiter.next());
        try {
            new Scanner("test").useDelimiter("(");
        } catch (PatternSyntaxException error) {
            System.out.println("bad-delimiter|" + error.getDescription() + "|" + error.getIndex());
        }

        Scanner closed = new Scanner("kept");
        closed.close();
        closed.close();
        System.out.println("closed|" + (closed.ioException() == null)
                + "|" + (closed.reset() == closed) + "|" + (closed.delimiter() == defaults));
        failure("closed-token", () -> closed.hasNext());
        failure("closed-line", () -> closed.nextLine());
        failure("remove", () -> closed.remove());
    }
}
