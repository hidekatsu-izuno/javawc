// Run with "java tools/RegexEmoji.java" from the checkout on JDK 21 and 25.
import java.io.DataOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;

class RegexEmoji {
    public static void main(String[] args) throws Exception {
        int release = Runtime.version().feature();
        if (release != 21 && release != 25) throw new IllegalArgumentException();
        Path path = Path.of("src/runtime_data/regex-emoji-" + release + ".bin");
        try (DataOutputStream out = new DataOutputStream(Files.newOutputStream(path))) {
            int last = -1;
            for (int cp = 0; cp <= Character.MAX_CODE_POINT; cp++) {
                int mask = (Character.isEmoji(cp) ? 1 : 0)
                    | (Character.isEmojiPresentation(cp) ? 2 : 0)
                    | (Character.isEmojiModifier(cp) ? 4 : 0)
                    | (Character.isEmojiModifierBase(cp) ? 8 : 0)
                    | (Character.isEmojiComponent(cp) ? 16 : 0)
                    | (Character.isExtendedPictographic(cp) ? 32 : 0);
                if (mask != last) out.writeInt((cp << 8) | mask);
                last = mask;
            }
        }
    }
}
