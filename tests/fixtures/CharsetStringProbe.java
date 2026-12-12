import java.io.ByteArrayOutputStream;
import java.io.UnsupportedEncodingException;

public class CharsetStringProbe {
    public static void main(String[] args) throws Exception {
        byte[] latin = "Åä".getBytes("IBM-819");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        bytes.write(latin);
        System.out.println(latin.length + " " + latin[0] + " " + bytes.toString("8859_1"));
        System.out.println(new String(latin, 1, 1, "ISO_8859_1"));
        System.out.println(new String("日本".getBytes("ISO-10646-UCS-2"), "X-UTF-16BE"));
        try {
            bytes.toString("no-such-charset");
        } catch (UnsupportedEncodingException e) {
            System.out.println(e.getMessage());
        }
        try {
            "text".getBytes("bad name");
        } catch (UnsupportedEncodingException e) {
            System.out.println(e.getMessage());
        }
        try {
            new String(latin, "missing-encoding");
        } catch (UnsupportedEncodingException e) {
            System.out.println(e.getMessage());
        }
        try {
            "text".getBytes((String)null);
        } catch (NullPointerException e) {
            System.out.println("null");
        }
    }
}
