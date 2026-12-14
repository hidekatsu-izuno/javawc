import java.awt.Font;
import java.awt.FontFormatException;
import java.io.ByteArrayInputStream;
import java.io.InputStream;

public class FontFormatsProbe {
    static void inspect(int format, InputStream input) throws Exception {
        try {
            Font face = Font.createFont(format, input);
            System.out.println(face.getName() + " " + face.getNumGlyphs() + " " + face.canDisplay(65));
        } catch (FontFormatException e) {
            System.out.println("invalid font");
        } catch (IllegalArgumentException e) {
            System.out.println("unknown format");
        }
    }

    public static void main(String[] args) throws Exception {
        for (String resource : new String[] { "/face.pfb", "/face.ttf" }) {
            for (int format : new int[] { Font.TRUETYPE_FONT, Font.TYPE1_FONT }) {
                try (InputStream stream = FontFormatsProbe.class.getResourceAsStream(resource)) {
                    inspect(format, stream);
                }
            }
        }
        for (int format : new int[] { Font.TYPE1_FONT, Font.TRUETYPE_FONT, 2 }) {
            inspect(format, new ByteArrayInputStream(new byte[64]));
        }
    }
}
