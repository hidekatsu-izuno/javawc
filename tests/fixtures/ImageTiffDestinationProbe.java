import java.awt.Point;
import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImageTiffDestinationProbe {
    static void read(File input, int type, int[][] bands, boolean partial) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("tiff").next();
        try (ImageInputStream stream = ImageIO.createImageInputStream(input)) {
            reader.setInput(stream);
            ImageReadParam p = reader.getDefaultReadParam();
            BufferedImage parent = new BufferedImage(47, 42, type);
            BufferedImage dest = parent.getSubimage(2, 1, 41, 39);
            for (int y = 0; y < 39; y++) {
                for (int x = 0; x < 41; x++) dest.setRGB(x, y, 0x815e4a26);
            }
            p.setDestination(dest);
            p.setSourceBands(bands[0]);
            p.setDestinationBands(bands[1]);
            if (partial) {
                p.setDestinationOffset(new Point(1, 1));
                p.setSourceSubsampling(2, 2, 1, 1);
            }
            if (reader.read(0, p) != dest) throw new AssertionError();
            int i = partial ? 1 : 0;
            for (int b = 0; b < dest.getRaster().getNumBands(); b++) {
                System.out.print(dest.getRaster().getSample(i, i, b) + ",");
            }
            System.out.println(Arrays.hashCode(parent.getRGB(0,0,47,42,null,0,47)));
        } finally {
            reader.dispose();
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        int[][][] pairs = {{null,null}, {{0},{1}}, {{3},{0}}, {{2,1,0},{0,1,2}},
            {{3,0,1,2},null}, {null,{3,0,1,2}}, {{0,1,2,3},{0,1,2,3}}};
        for (String name : args) {
            boolean indexed = name.contains("Palette");
            int[] types = indexed ? new int[]{1,5,10,11,12,13} : new int[]{1,2,3,5,6,7};
            int[][][] selections = indexed ? new int[][][]{{null,null},{{0},{0}},{{0},{1}}} : pairs;
            for (int type : types) {
                for (int[][] pair : selections) {
                    for (boolean partial : new boolean[]{false,true}) {
                        System.out.print(name + " " + type + " " + Arrays.deepToString(pair) + " " + partial + " ");
                        try { read(new File(name), type, pair, partial); }
                        catch (RuntimeException | java.io.IOException e) { System.out.println(e.getClass().getName()); }
                    }
                }
            }
        }
    }
}
