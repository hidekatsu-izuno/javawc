import java.util.InputMismatchException;
import java.util.NoSuchElementException;
import java.util.Scanner;
import java.util.regex.MatchResult;
import java.util.regex.Pattern;

public class ScannerPatternProbe {
    static void match(Scanner scanner) {
        try {
            MatchResult m = scanner.match();
            System.out.println(m.start() + "/" + m.end() + "/" + m.groupCount() + "/"
                    + m.group().replace("\r", "R").replace("\n", "N"));
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        Pattern pair = Pattern.compile("([a-z]+)=(\\d+)");
        Scanner scanner = new Scanner("  abc=42  TRUE fALSe falsehood  xyz");
        match(scanner);
        System.out.println(scanner.hasNext(pair) + "/" + scanner.hasNext(pair));
        MatchResult saved = scanner.match();
        System.out.println(saved.group(1) + "/" + saved.group(2) + "/" + saved.start(2));
        System.out.println(scanner.next(pair));
        match(scanner);
        System.out.println(scanner.hasNextBoolean() + "/" + scanner.nextBoolean());
        match(scanner);
        System.out.println(scanner.nextBoolean() + "/" + scanner.hasNextBoolean());
        match(scanner);
        try {
            scanner.nextBoolean();
        } catch (InputMismatchException e) {
            System.out.println("mismatch/" + scanner.next());
        }
        match(scanner);
        System.out.println(scanner.hasNext("x") + "/" + scanner.hasNext("x.z"));
        System.out.println(scanner.next("x.z") + "/" + scanner.hasNextBoolean());
        System.out.println(saved.group(2));
        try {
            scanner.next(pair);
        } catch (NoSuchElementException e) {
            System.out.println(e.getClass().getName());
        }
        Scanner mixed = new Scanner("    alpha beta\r\nlast");
        try {
            mixed.next("beta");
        } catch (InputMismatchException e) {
            System.out.println("[" + mixed.nextLine() + "]");
        }
        match(mixed);
        System.out.println(mixed.hasNextLine());
        match(mixed);
        System.out.println(mixed.nextLine());
        mixed.close();
        match(mixed);
        try {
            mixed.hasNext(pair);
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        Scanner custom = new Scanner("left,,right").useDelimiter(",");
        System.out.println(custom.next("left") + "/" + custom.next("") + "/" + custom.hasNext("^right$"));
        System.out.println(custom.next("(?<=,)right$"));
    }
}
