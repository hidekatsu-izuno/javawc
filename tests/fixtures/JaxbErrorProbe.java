import jakarta.xml.bind.*;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;

@SuppressWarnings("deprecation")
public class JaxbErrorProbe {
    static void check(JAXBException error) {
        System.out.println(error.getMessage() + "/" + error.getErrorCode() + "/"
                + (error.getCause() == error.getLinkedException()));
        System.out.println(error.toString().substring(error.getClass().getName().lastIndexOf('.') + 1));
    }

    public static void main(String[] args) {
        Exception source = new IllegalArgumentException("source");
        check(new JAXBException("message"));
        check(new MarshalException("marshal", "code"));
        check(new UnmarshalException(source));
        check(new ValidationException("validation", source));
        check(new PropertyException("property", "E1", source));
        check(new PropertyException("item", (Object) 42));
        try {
            new PropertyException("item", (Object) null);
        } catch (NullPointerException expected) {
            System.out.println("null property");
        }
        JAXBException x = new MarshalException("outer", "error", source);
        Throwable replaced = new Exception("replaced");
        x.initCause(replaced);
        System.out.println(x.getCause() == source);
        x.setLinkedException(replaced);
        System.out.println(x.getCause() == replaced && x.getLinkedException() == replaced);
        StringWriter text = new StringWriter();
        x.printStackTrace(new PrintWriter(text));
        System.out.println(text.toString().contains("Caused by: java.lang.Exception: replaced"));
        x.setLinkedException(null);
        check(x);
        TypeConstraintException y = new TypeConstraintException("bad type", "T1", source);
        System.out.println(y.getErrorCode() + "/" + y.getCause() + "/" + (y.getLinkedException() == source));
        System.out.println(y.toString().substring(y.getClass().getName().lastIndexOf('.') + 1));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        y.printStackTrace(new PrintStream(bytes));
        String trace = bytes.toString();
        System.out.println(trace.startsWith(source.toString()) + "/" + trace.contains("linked to"));
        y.initCause(replaced);
        y.setLinkedException(null);
        System.out.println(y.getCause() == replaced && y.getLinkedException() == null);
        DataBindingException z = new DataBindingException(source);
        System.out.println(z.getMessage() + "/" + (z.getCause() == source));
        System.out.println(new DataBindingException("failure", source).getMessage());
    }
}
