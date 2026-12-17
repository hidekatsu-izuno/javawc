import java.io.ByteArrayOutputStream;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.io.Writer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;

public class DefaultCodecProbe {
    static final String TEXT = "Aé日😀";

    static void units(String s) {
        for (int i = 0; i < s.length(); i++) {
            System.out.print((int) s.charAt(i));
            System.out.print(' ');
        }
        System.out.println();
    }

    static void report() throws Exception {
        System.out.println(Charset.defaultCharset().name());
        System.out.println(Arrays.toString(TEXT.getBytes()));
        System.out.println(Arrays.toString(TEXT.getBytes(StandardCharsets.UTF_8)));
        byte[] data = {65, 0, (byte) 195, (byte) 169, 66, 67};
        units(new String(data));
        units(new String(data, 1, 4));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (OutputStreamWriter writer = new OutputStreamWriter(out)) {
            System.out.println(writer.getEncoding());
            writer.write(TEXT, 0, 4);
            writer.write(TEXT, 4, 1);
        }
        System.out.println(Arrays.toString(out.toByteArray()));
        units(out.toString());
        out.reset();
        try (PrintWriter writer = new PrintWriter(out)) {
            writer.print(TEXT);
        }
        System.out.println(Arrays.toString(out.toByteArray()));
    }

    public static void main(String[] args) throws Exception {
        report();
        System.setProperty("file.encoding", "UTF-16BE");
        report();
        try (Writer writer = Files.newBufferedWriter(Paths.get("nio.txt"))) {
            writer.write(TEXT);
        }
        try (FileWriter writer = new FileWriter("default.txt")) {
            writer.write(TEXT);
        }
        try (FileReader reader = new FileReader("default.txt")) {
            System.out.println(reader.getEncoding());
            int unit;
            while ((unit = reader.read()) != -1) System.out.println(unit);
        }
        try (java.io.BufferedReader reader = Files.newBufferedReader(Paths.get("nio.txt"))) {
            units(reader.readLine());
        }
    }
}
