import java.io.*;

public class IoExceptionCauseProbe {
    static void check(ObjectStreamException error, Throwable cause) {
        System.out.println(error.getMessage());
        System.out.println(error.getCause() == cause);
        try {
            error.initCause(new Exception());
            throw new AssertionError("cause changed");
        } catch (IllegalStateException expected) {
            System.out.println("locked");
        }
    }
    public static void main(String[] args) {
        IOException cause = new IOException("nested");
        check(new InvalidClassException("named", "reason", cause), cause);
        check(new InvalidClassException("reason", cause), cause);
        check(new InvalidObjectException("object", cause), cause);
        check(new InvalidClassException(null, null, null), null);
        check(new InvalidObjectException(null, null), null);
    }
}
