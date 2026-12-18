import java.io.*;
import java.net.SocketTimeoutException;

@SuppressWarnings("deprecation")
public class IoExceptionProbe {
    public static void main(String[] args) throws Exception {
        InvalidClassException invalid = new InvalidClassException("Entry", (String) null);
        System.out.println(invalid.classname);
        System.out.println(invalid.getMessage());
        invalid.classname = "Changed";
        System.out.println(invalid.getMessage());
        invalid.classname = null;
        System.out.println(invalid.getMessage() == null);
        IOException cause = new IOException("cause");
        invalid.initCause(cause);
        System.out.println(invalid.getCause() == cause);
        InvalidClassException plain = new InvalidClassException("problem");
        System.out.println(plain.classname == null);
        plain.classname = "Item";
        System.out.println(plain.getMessage());

        WriteAbortedException aborted = new WriteAbortedException(null, cause);
        System.out.println(aborted.detail == cause);
        System.out.println(aborted.getMessage());
        aborted.detail = plain;
        System.out.println(aborted.getCause() == plain);
        System.out.println(aborted.getMessage());
        aborted.detail = null;
        System.out.println(aborted.getCause() == null && aborted.getMessage() == null);

        InterruptedIOException interrupted = new InterruptedIOException("interrupted");
        System.out.println(interrupted.bytesTransferred);
        SocketTimeoutException timed = new SocketTimeoutException("timeout");
        interrupted = timed;
        interrupted.bytesTransferred = 65537;
        System.out.println(timed.bytesTransferred);
        System.out.println(timed.getMessage());
    }
}
