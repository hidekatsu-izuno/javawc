import java.awt.Point;
import java.awt.image.*;
import java.io.*;
import java.util.Arrays;
import java.util.Base64;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImagePngReadBandsProbe {
    static final int[] R = {0}, B = {2}, RGB = {0,1,2}, BGR = {2,1,0}, ARGB = {3,0,1,2};
    static final int[][][] SELECTIONS = {
        {R,R}, {B,R}, {R,B}, {R,null}, {null,B}, {RGB,RGB}, {BGR,null}, {null,BGR},
        {BGR,RGB}, {BGR,BGR}, {ARGB,null}, {null,ARGB}, {ARGB,ARGB},
        {{1,0},{0,1}}, {{0,1},{1,0}}, {{0,1},R}, {{4},R}, {R,{4}}, {{},{}},
        {BGR,{1,2,3}}, {null,{1,2,3}}, {null,{3}}, {null,R}
    };

    static byte[] input(int kind, boolean interlace) throws Exception {
        BufferedImage image = new BufferedImage(9, 7, kind);
        for (int y=0; y<7; y++) for (int x=0; x<9; x++)
            image.setRGB(x, y, ((x * 23 + y) << 24) | (x * 25 << 16) | (y * 37 << 8) | (x + y));
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setProgressiveMode(interlace ? 1 : 0);
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
        return bytes.toByteArray();
    }

    static void check(byte[] input, int type, boolean partial) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(input))) {
            reader.setInput(in);
            for (int[][] bands : SELECTIONS) {
                ImageReadParam p = reader.getDefaultReadParam();
                p.setSourceBands(bands[0]);
                p.setDestinationBands(bands[1]);
                p.setSourceSubsampling(2, 2, 0, 0);
                p.setDestinationOffset(new Point(1, 1));
                if (partial) p.setSourceProgressivePasses(0, 4);
                BufferedImage target = null;
                if (type != 0) {
                    target = new BufferedImage(9, 7, type).getSubimage(1, 1, 6, 5);
                    for (int y=0; y<5; y++) for (int x=0; x<6; x++) target.setRGB(x,y,0xa1234567);
                    p.setDestination(target);
                }
                System.out.print(type + " " + Arrays.toString(bands[0]) + "/" + Arrays.toString(bands[1]) + " ");
                try {
                    BufferedImage image = reader.read(0, p);
                    if (target != null && target != image) throw new AssertionError();
                    Raster r = image.getRaster();
                    int hash=1;
                    for (int y=0; y<image.getHeight(); y++) for (int x=0; x<image.getWidth(); x++)
                        for (int b=0; b<r.getNumBands(); b++) hash = hash*31 + r.getSample(x,y,b);
                    System.out.println(image.getType() + "/" + hash);
                } catch (RuntimeException | IIOException e) { System.out.println(e.getClass().getName()); }
            }
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int kind : new int[]{1,2,10,11,12,13}) {
            System.out.println("input " + kind);
            byte[] data = input(kind, false);
            for (int type : new int[]{0,1,2,5,6,8,10,11,12,13}) check(data, type, false);
            System.out.println("partial " + kind);
            data = input(kind, true);
            check(data, 0, true);
            check(data, 6, true);
        }

        // RGB and gray with a transparent key, then explicit gray-alpha at two depths.
        for (String encoded : new String[]{
                "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAABV+fA3AAAABnRSTlMACgAyAGRJJouPAAAAF0lEQVR4nGPgMkrhNk7lMUnDZDAMETkARR8oHjQrlbIAAAAASUVORK5CYII=",
                "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAAAAAD/8Di8AAAAAnRSTlMAUB34nMwAAAAQSURBVHicYwgIDIIgBgpYALnnE/C9u671AAAAAElFTkSuQmCC",
                "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAQAAABwkq/rAAAAFElEQVR4nGPgiuKO5olBJhnoLgQAe6AZG572w2MAAAAASUVORK5CYII=",
                "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHEAQAAAAgAnOoAAAAGklEQVR4nGNg0vL0ZdL29GPS8fTHxWYY1ooAR7YwPbg2oi8AAAAASUVORK5CYII=",
        }) {
            byte[] data = Base64.getDecoder().decode(encoded);
            System.out.println("samples " + data[24] + "/" + data[25]);
            for (int type : new int[]{0, 5, 6, 10, 11}) check(data, type, false);
        }
    }
}
