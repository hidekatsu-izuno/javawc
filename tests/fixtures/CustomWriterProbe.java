import java.io.ByteArrayOutputStream;
import java.io.OutputStreamWriter;
import java.nio.charset.Charset;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.UnmappableCharacterException;

public class CustomWriterProbe {
    public static void main(String[] args) throws Exception {
        Charset cs = new CustomCoderProbe.Shift();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(out, "x-shift");
        writer.write("Aβ");
        System.out.println(writer.getEncoding() + " " + out.size());
        writer.flush();
        System.out.println(out.size() + " " + out.toString(cs.name()));
        writer.write('B');
        writer.close();
        System.out.println(writer.getEncoding() == null);
        System.out.println(out.toString(cs.name()));

        out.reset();
        writer = new OutputStreamWriter(out, cs);
        char[] chars = new char[9000];
        java.util.Arrays.fill(chars, 'X');
        writer.write(chars, 2, 8997);
        writer.close();
        System.out.println(out.size() + " " + out.toByteArray()[8996]);

        out.reset();
        CharsetEncoder encoder = cs.newEncoder();
        writer = new OutputStreamWriter(out, encoder);
        try {
            writer.write("β");
        } catch (UnmappableCharacterException e) {
            System.out.println("error " + e.getInputLength());
        }
        writer.write("ok");
        writer.close();
        System.out.println(out.toString(cs.name()));

        out.reset();
        writer = new OutputStreamWriter(out, "IBM-819");
        writer.write("Åä");
        writer.close();
        System.out.println(out.toString("8859_1"));
    }
}
