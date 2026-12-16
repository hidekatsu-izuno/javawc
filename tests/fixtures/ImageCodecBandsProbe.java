import java.awt.image.BufferedImage;
import java.io.*;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImageCodecBandsProbe {
    static final int[] R = {0}, G = {1}, B = {2}, RGB = {0,1,2}, BGR = {2,1,0};
    static final int[][][] PAIRS = {
        {null, null}, {R,null}, {null,R}, {R,R}, {B,R}, {R,B}, {G,G}, {BGR,null},
        {null,BGR}, {BGR,RGB}, {BGR,BGR}, {{2,0},{0,2}}, {{1,0},{0,2}},
        {{4},R}, {R,{4}}, {{},{}}, {{0,1},R}
    };

    static BufferedImage image(int kind) {
        BufferedImage image = new BufferedImage(9,7,kind);
        for (int y=0; y<7; y++) for (int x=0; x<9; x++)
            image.setRGB(x,y,0xff000000 | (x*27 << 16) | (y*40 << 8) | (x+y));
        return image;
    }

    static byte[] encode(String format, BufferedImage image, int[] bands) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName(format).next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setSourceBands(bands);
            writer.write(null, new IIOImage(image,null,null), p);
        } finally { writer.dispose(); }
        return bytes.toByteArray();
    }

    static void show(BufferedImage image) {
        int w=image.getWidth(), h=image.getHeight();
        System.out.println(Arrays.hashCode(image.getRGB(0,0,w,h,null,0,w)));
    }

    static void read(String format, byte[] data, int type, int[][] pair) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName(format).next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceBands(pair[0]);
            p.setDestinationBands(pair[1]);
            BufferedImage target = null;
            if (type != 0) {
                target = new BufferedImage(12,9,type).getSubimage(1,1,9,7);
                for (int y=0; y<7; y++) for (int x=0; x<9; x++) target.setRGB(x,y,0x815e4a26);
                p.setDestination(target);
            }
            BufferedImage result = reader.read(0,p);
            if (target != null && target != result) throw new AssertionError();
            show(result);
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (String format : args) {
            boolean tiff = "tiff".equals(format);
            BufferedImage source = image("wbmp".equals(format) ? 12 : 1);
            if (!tiff) {
                for (int[] bands : new int[][]{null, R, G, BGR, {}, {0,1}, {9}}) {
                    System.out.print(format + " write " + Arrays.toString(bands) + " ");
                    try { show(ImageIO.read(new ByteArrayInputStream(encode(format,source,bands)))); }
                    catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
                }
            }
            if (tiff) {
                BufferedImage rgba = image(2);
                rgba.setRGB(4,3,0x64102a49);
                byte[] four = encode(format,rgba,null);
                for (int type : new int[]{0,2,6}) {
                    for (int[][] pair : new int[][][]{
                            {null,null}, {{3},R}, {G,{3}}, {{3,0,2,1},null}, {BGR,RGB}}) {
                        System.out.print("rgba " + type + " " + Arrays.toString(pair[0])
                                + "/" + Arrays.toString(pair[1]) + " ");
                        read(format,four,type,pair);
                    }
                }
            }
            byte[] data = encode(format,source,null);
            for (int type : tiff ? new int[]{0,1,5,6,10} : new int[]{0}) {
                for (int[][] pair : PAIRS) {
                    System.out.print(format + " " + type + " " + Arrays.toString(pair[0])
                            + "/" + Arrays.toString(pair[1]) + " ");
                    try { read(format,data,type,pair); }
                    catch (RuntimeException | IIOException e) { System.out.println(e.getClass().getName()); }
                }
            }
        }
    }
}
