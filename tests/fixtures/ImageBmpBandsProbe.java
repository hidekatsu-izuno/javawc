import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.awt.image.ComponentSampleModel;
import java.io.*;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.plugins.bmp.BMPImageWriteParam;
import javax.imageio.stream.*;

public class ImageBmpBandsProbe {
    static final int[] R = {0}, B = {2}, RGB = {0,1,2}, BGR = {2,1,0};
    static final int[][][] MAPS = {
        {null,null}, {R,null}, {null,B}, {R,B}, {B,R}, {BGR,RGB}, {RGB,BGR},
        {BGR,BGR}, {{1,2,0},RGB}, {RGB,{1,2,0}}, {{0,2},{2,0}},
        {{0,2,1},RGB}, {{1,0,2},RGB}, {{2,0,1},RGB},
        {{0,2},R}, {R,{0,2}}, {{},{}}, {{3},R}, {R,{3}}
    };
    static BufferedImage image(int kind) {
        BufferedImage src = new BufferedImage(9,7,kind);
        for (int y=0; y<7; y++) for (int x=0; x<9; x++)
            src.setRGB(x,y,0xff000000 | (x*27 << 16) | (y*40 << 8) | (x+y));
        return src;
    }
    static byte[] encode(BufferedImage src, int[] bands, boolean region) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("bmp").next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            BMPImageWriteParam p = (BMPImageWriteParam) writer.getDefaultWriteParam();
            p.setSourceBands(bands);
            if (region) {
                p.setTopDown(true);
                p.setSourceRegion(new Rectangle(1,1,7,5));
                p.setSourceSubsampling(2,2,0,0);
            }
            writer.write(null, new IIOImage(src,null,null), p);
        } finally { writer.dispose(); }
        return bytes.toByteArray();
    }
    static void show(BufferedImage image) {
        int w=image.getWidth(), h=image.getHeight();
        System.out.println(w + "/" + h + "/" + Arrays.hashCode(image.getRGB(0,0,w,h,null,0,w)));
    }
    static void read(byte[] data, int[][] pair, int mode) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("bmp").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceBands(pair[0]);
            p.setDestinationBands(pair[1]);
            if (mode > 0) {
                BufferedImage dest = new BufferedImage(9,7,BufferedImage.TYPE_3BYTE_BGR);
                for (int y=0; y<7; y++) for (int x=0; x<9; x++) dest.setRGB(x,y,0xff224466);
                p.setDestination(dest);
            }
            if (mode == 2) {
                p.setSourceRegion(new Rectangle(1,1,7,5));
                p.setSourceSubsampling(2,2,0,0);
            }
            BufferedImage result = reader.read(0,p);
            ComponentSampleModel m = (ComponentSampleModel)result.getSampleModel();
            System.out.print(result.getType() + " " + Arrays.toString(m.getBandOffsets()) + " "
                    + m.getScanlineStride() + " " + m.getOffset(1,1,1) + " ");
            BufferedImage child = result.getSubimage(1,1,3,2);
            System.out.print(child.getType() + " " + (child.getSampleModel() == m) + " "
                    + Arrays.toString(result.getRaster().getPixel(2,2,(int[])null)) + " ");
            show(result);
        } finally { reader.dispose(); }
    }
    // The JDK can address a neighbouring pixel for an invalid byte offset.
    // Check the guest's stricter policy separately from the differential cases.
    static void invalidPartialRead(byte[] data) throws Exception {
        int[][][] invalid = {
            {{3}, R}, {R, {3}}, {{0,3}, R}, {{0,1}, {0,3}},
            {{0,1,2,3}, RGB}, {{0,1,2,3}, {0,1,2,3}},
            {{Integer.MAX_VALUE}, R}, {R, {Integer.MAX_VALUE}}
        };
        for (int[][] pair : invalid) {
            BufferedImage dest = image(BufferedImage.TYPE_3BYTE_BGR);
            int[] before = dest.getRGB(0, 0, 9, 7, null, 0, 9);
            ImageReader reader = ImageIO.getImageReadersByFormatName("bmp").next();
            try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(data))) {
                reader.setInput(in);
                ImageReadParam param = reader.getDefaultReadParam();
                param.setDestination(dest);
                param.setSourceRegion(new Rectangle(1, 1, 7, 5));
                param.setSourceSubsampling(2, 2, 0, 0);
                param.setSourceBands(pair[0]);
                param.setDestinationBands(pair[1]);
                try {
                    reader.read(0, param);
                    throw new AssertionError("invalid band accepted");
                } catch (IllegalArgumentException expected) {
                    if (!Arrays.equals(before, dest.getRGB(0, 0, 9, 7, null, 0, 9)))
                        throw new AssertionError("destination changed");
                }
            } finally { reader.dispose(); }
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        // Reference-only diagnostic for the documented OpenJDK differences.
        boolean diagnostic = args.length > 0 && "diagnostic".equals(args[0]);
        if (diagnostic) for (int kind : new int[]{1,5,4}) {
            BufferedImage src = image(kind);
            for (boolean region : new boolean[]{false,true}) {
                for (int[] bands : new int[][]{null, R, B, {0,1}, RGB, BGR, {1,2,0}, {3}, {}}) {
                    System.out.print("write " + kind + " " + region + " " + Arrays.toString(bands) + " ");
                    try {
                        byte[] data = encode(src,bands,region);
                        System.out.print(data[28] + " ");
                        show(ImageIO.read(new ByteArrayInputStream(data)));
                    } catch (RuntimeException | IOException e) { System.out.println(e.getClass().getName()); }
                }
            }
        }
        byte[] data = encode(image(1),null,false);
        if (args.length > 0 && "strict".equals(args[0])) invalidPartialRead(data);
        for (int mode=0; mode<3; mode++) for (int[][] pair : MAPS) {
            if (mode == 2 && !diagnostic && (Arrays.equals(pair[0],new int[]{3})
                    || Arrays.equals(pair[1],new int[]{3}))) continue;
            System.out.print("read " + mode + " " + Arrays.toString(pair[0]) + "/" + Arrays.toString(pair[1]) + " ");
            try { read(data,pair,mode); }
            catch (RuntimeException | IOException e) { System.out.println(e.getClass().getName()); }
        }
    }
}
