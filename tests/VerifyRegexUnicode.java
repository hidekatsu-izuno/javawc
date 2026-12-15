// Check every code point against the selected reference JDK, including holes
// in each block, aliases, surrogate code points and version-dependent ranges.
import java.io.*;
import java.nio.file.*;
import java.util.*;

public class VerifyRegexUnicode {
    private static final Path DATA = Paths.get("src/runtime_data");

    public static void main(String[] args) throws IOException {
        int release = Integer.parseInt(System.getProperty("java.specification.version").replace("1.", ""));
        Character.UnicodeBlock[] blocks = new Character.UnicodeBlock[Character.MAX_CODE_POINT + 1];
        Set<String> seen = new HashSet<>();
        for (String row : Files.readAllLines(DATA.resolve("regex-blocks.tsv"))) {
            String[] cols = row.split("\t");
            if (Integer.parseInt(cols[0]) > release || !seen.add(cols[3])) continue;
            Character.UnicodeBlock block = Character.UnicodeBlock.forName(cols[3]);
            for (int i = 4; i < cols.length; ++i) {
                if (Character.UnicodeBlock.forName(cols[i]) != block) throw new AssertionError(cols[i]);
            }
            Arrays.fill(blocks, Integer.parseInt(cols[1], 16), Integer.parseInt(cols[2], 16) + 1, block);
        }
        List<Character.UnicodeScript> scripts = new ArrayList<>();
        for (String row : Files.readAllLines(DATA.resolve("regex-scripts.tsv"))) {
            String[] cols = row.split("\t");
            Character.UnicodeScript script = null;
            if (Integer.parseInt(cols[0]) <= release) {
                script = Character.UnicodeScript.forName(cols[1]);
                for (int i = 2; i < cols.length; ++i) {
                    if (Character.UnicodeScript.forName(cols[i]) != script) throw new AssertionError(cols[i]);
                }
            }
            scripts.add(script);
        }
        try (DataInputStream table = new DataInputStream(new BufferedInputStream(
                Files.newInputStream(DATA.resolve("regex-scripts-" + release + ".bin"))))) {
            int next = table.readInt();
            Character.UnicodeScript script = null;
            for (int cp = 0; cp < blocks.length; ++cp) {
                if ((next >>> 8) == cp) {
                    script = scripts.get(next & 255);
                    next = table.available() > 0 ? table.readInt() : -1;
                }
                Character.UnicodeScript actual = Character.getType(cp) == Character.UNASSIGNED
                        ? Character.UnicodeScript.UNKNOWN : script;
                if (blocks[cp] != Character.UnicodeBlock.of(cp) || actual != Character.UnicodeScript.of(cp)) {
                    throw new AssertionError(String.format("Java %d U+%04X %s/%s %s/%s", release, cp,
                            blocks[cp], Character.UnicodeBlock.of(cp), actual, Character.UnicodeScript.of(cp)));
                }
            }
            if (next != -1) throw new AssertionError("Trailing script entries");
        }
        System.out.println("PASS Java " + release + " blocks and scripts for " + blocks.length + " code points");
    }
}
