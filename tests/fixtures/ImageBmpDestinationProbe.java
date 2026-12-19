import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.*;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

// With "converted", use the JDK color conversion for each destination type
// as the reference. Without it, exercise the BMP reader itself on either VM.
public class ImageBmpDestinationProbe {
    static void read(byte[] data, int kind, boolean region, BufferedImage reference) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("bmp").next();
        BufferedImage dest = new BufferedImage(9, 7, kind);
        for (int y=0; y<7; y++) for (int x=0; x<9; x++) dest.setRGB(x,y,0xff224466);
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setDestination(dest);
            if (region) p.setSourceRegion(new Rectangle(1,1,4,3));
            try {
                if (reference == null) {
                    System.out.print(reader.read(0, p) == dest);
                } else {
                    int start = region ? 1 : 0;
                    for (int y = 0; y < (region ? 3 : 7); y++)
                        for (int x = 0; x < (region ? 4 : 9); x++)
                            dest.setRGB(x, y, reference.getRGB(start + x, start + y));
                    System.out.print(true);
                }
            } catch (RuntimeException | IOException ex) {
                System.out.print(ex.getClass().getName());
            }
            System.out.println(" " + Arrays.hashCode(dest.getRGB(0,0,9,7,null,0,9)));
        } finally {
            reader.dispose();
        }
    }
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        BufferedImage src = new BufferedImage(9, 7, BufferedImage.TYPE_3BYTE_BGR);
        for (int y=0; y<7; y++) for (int x=0; x<9; x++)
            src.setRGB(x,y,0xff000000 | (x*27 << 16) | (y*40 << 8) | (x+y));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ImageIO.write(src, "bmp", out);
        byte[] data = out.toByteArray();
        BufferedImage reference = args.length > 0 && args[0].equals("converted")
            ? ImageIO.read(new ByteArrayInputStream(data)) : null;
        for (int kind=1; kind<=13; kind++) for (boolean region : new boolean[]{false,true}) {
            System.out.print(kind + " " + region + " ");
            read(data, kind, region, reference);
        }
    }
}
