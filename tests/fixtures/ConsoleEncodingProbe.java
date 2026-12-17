import java.io.ByteArrayOutputStream;
import java.io.PrintStream;

public class ConsoleEncodingProbe {
    static void write(PrintStream stream) {
        stream.print("Aé日");
        stream.print('\ud83d');
        stream.print('\ude00');
        stream.print(123);
        stream.println(true);
    }
    public static void main(String[] args) throws Exception {
        System.setProperty("file.encoding", "US-ASCII");
        System.setProperty("stdout.encoding", "US-ASCII");
        System.setProperty("stderr.encoding", "US-ASCII");
        write(System.out);
        write(System.err);
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        PrintStream capture = new PrintStream(buffer);
        write(capture);
        System.out.write(buffer.toByteArray());
        System.out.flush();
    }
}
