import java.util.NoSuchElementException;

public class NoSuchElementCauseProbe {
    public static void main(String[] args) {
        Throwable cause = new Exception("empty");
        NoSuchElementException first = new NoSuchElementException(cause);
        NoSuchElementException second = new NoSuchElementException("missing", cause);
        if (first.getCause() != cause || second.getCause() != cause) throw new AssertionError();
        System.out.println(first.getMessage());
        System.out.println(second.getMessage());
    }
}
