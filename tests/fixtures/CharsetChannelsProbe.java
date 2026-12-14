import java.io.*;
import java.nio.channels.*;
import static java.nio.charset.StandardCharsets.*;

public final class CharsetChannelsProbe {
    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (Writer w = Channels.newWriter(Channels.newChannel(bytes), UTF_16LE)) {
            w.write("𝄞音");
        }
        System.out.println(bytes.size());
        try (Reader r = Channels.newReader(Channels.newChannel(new ByteArrayInputStream(bytes.toByteArray())), UTF_16LE)) {
            System.out.println(r.read() + ":" + r.read() + ":" + r.read() + ":" + r.read());
        }
    }
}
