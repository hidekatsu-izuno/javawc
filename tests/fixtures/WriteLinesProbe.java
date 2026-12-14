import java.io.IOException;
import java.nio.CharBuffer;
import java.nio.charset.UnmappableCharacterException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;

import static java.nio.charset.StandardCharsets.*;
import static java.nio.file.StandardOpenOption.*;

public final class WriteLinesProbe {
    static final class Failing implements Iterable<CharSequence>, Iterator<CharSequence> {
        int count;
        public Iterator<CharSequence> iterator() { return this; }
        public boolean hasNext() { return true; }
        public CharSequence next() {
            if (++count == 2) throw new IllegalStateException("iteration failed");
            return "first";
        }
    }

    public static void main(String[] args) throws IOException {
        Path file = Paths.get("lines");
        Iterable<CharSequence> lines = Arrays.<CharSequence>asList(
            new StringBuilder("hello"), null, "", CharBuffer.wrap("世界"));
        System.out.println(Files.write(file, lines) == file);
        Files.write(file, Arrays.asList("one", "two"), APPEND);
        System.out.println(new String(Files.readAllBytes(file), UTF_8));
        Path wide = Paths.get("wide");
        System.out.println(Files.write(wide, lines, UTF_16LE, CREATE_NEW) == wide);
        System.out.println(new String(Files.readAllBytes(wide), UTF_16LE));
        Path partial = Paths.get("partial");
        try { Files.write(partial, new Failing()); }
        catch (IllegalStateException expected) { System.out.println(expected.getMessage()); }
        System.out.println(new String(Files.readAllBytes(partial), UTF_8));
        Files.write(partial, Collections.<String>emptyList());
        System.out.println(Files.size(partial));
        try { Files.write(partial, Arrays.asList("a", "あ"), US_ASCII); }
        catch (UnmappableCharacterException expected) { System.out.println("unmappable"); }
    }
}
