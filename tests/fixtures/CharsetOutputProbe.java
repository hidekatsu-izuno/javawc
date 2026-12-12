import java.io.ByteArrayOutputStream;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class CharsetOutputProbe {
    public static void main(String[] args) throws Exception {
        Charset shift = new CustomCoderProbe.Shift();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write("ABC".getBytes(shift));
        System.out.println(out.toString(shift));
        System.out.println(out.toString(StandardCharsets.UTF_8));
        out.write(255);
        System.out.println(out.toString(shift).charAt(3) == '\ufffd');
        System.out.println(out.size());
        try {
            out.toString((Charset)null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
