import java.awt.Dimension;
import java.awt.Point;
import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.util.Arrays;
import java.util.Locale;
import javax.imageio.IIOParam;
import javax.imageio.ImageReadParam;
import javax.imageio.ImageWriteParam;
import javax.imageio.plugins.bmp.BMPImageWriteParam;
import javax.imageio.plugins.jpeg.JPEGHuffmanTable;
import javax.imageio.plugins.jpeg.JPEGImageReadParam;
import javax.imageio.plugins.jpeg.JPEGImageWriteParam;
import javax.imageio.plugins.jpeg.JPEGQTable;

public class ImageParamsProbe {
    static void common(IIOParam p) {
        System.out.println(p.getSourceRegion() == null);
        System.out.println(p.getSourceXSubsampling() + " " + p.getSourceYSubsampling());
        p.setSourceSubsampling(3, 4, 1, 2);
        System.out.println(p.getSourceXSubsampling() + " " + p.getSourceYSubsampling()
                + " " + p.getSubsamplingXOffset() + " " + p.getSubsamplingYOffset());
        Rectangle region = new Rectangle(2, 3, 7, 6);
        p.setSourceRegion(region);
        region.setBounds(0, 0, 0, 0);
        System.out.println(p.getSourceRegion().getWidth());
        try {
            p.setSourceSubsampling(9, 9, 8, 8);
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(p.getSourceXSubsampling());
        try {
            p.setSourceRegion(new Rectangle(0, 0, 1, 1));
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        Point dest = new Point(-4, 8);
        p.setDestinationOffset(dest);
        dest.setLocation(1, 2);
        System.out.println(p.getDestinationOffset().getX());
        int[] bands = {2, 1};
        p.setSourceBands(bands);
        bands[0] = 4;
        p.getSourceBands()[1] = 4;
        System.out.println(Arrays.toString(p.getSourceBands()));
        try {
            p.setSourceBands(new int[] {1, 1});
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(p.hasController());
        p.setController(param -> param.getSourceXSubsampling() == 3);
        System.out.println(p.activateController());
        p.setController(null);
        p.setSourceRegion(null);
        p.setSourceBands(null);
        System.out.println(p.getSourceBands() == null);
    }

    static void write(ImageWriteParam p) {
        System.out.println(p.getLocale() == Locale.ENGLISH);
        System.out.println(p.canWriteCompressed() + " " + p.canWriteProgressive()
                + " " + p.canWriteTiles() + " " + p.canOffsetTiles());
        System.out.println(p.getCompressionMode());
        try {
            p.getCompressionQuality();
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        String[] formats = p.getCompressionTypes();
        formats[0] = "changed";
        System.out.println(Arrays.toString(p.getCompressionTypes()));
        p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
        System.out.println(p.getCompressionType());
        p.setCompressionType(p.getCompressionTypes()[0]);
        try {
            p.setCompressionType("unknown");
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(p.getLocalizedCompressionTypeName());
        System.out.println(p.isCompressionLossless());
        System.out.println(p.getCompressionQuality());
        p.setCompressionQuality(0.5f);
        System.out.println(p.getCompressionQuality() + " " + p.getBitRate(0.5f));
        System.out.println(Arrays.toString(p.getCompressionQualityDescriptions()));
        System.out.println(Arrays.toString(p.getCompressionQualityValues()));
        try {
            p.setCompressionQuality(1.01f);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        p.unsetCompression();
        System.out.println(p.getCompressionType());
    }

    static final class ReaderParams extends ImageReadParam {
        void probe() {
            canSetSourceRenderSize = true;
            defaultController = param -> true;
            setController(defaultController);
            System.out.println(getDefaultController() == controller);
            setSourceSubsampling(3, 4, 1, 2);
            System.out.println(sourceXSubsampling + " " + sourceYSubsampling + " "
                    + subsamplingXOffset + " " + subsamplingYOffset);
            sourceRegion = new Rectangle(1, 2, 10, 12);
            sourceBands = new int[] {1};
            destinationBands = new int[] {0};
            System.out.println(getSourceRegion().getWidth() + " " + getSourceBands()[0]
                    + " " + getDestinationBands()[0] + " " + destinationOffset.getX());
            System.out.println(destination == null && destinationType == null);
            setSourceProgressivePasses(2, 7);
            System.out.println(minProgressivePass + " " + numProgressivePasses);
            Dimension d = new Dimension(5, 7);
            setSourceRenderSize(d);
            d.width = 10;
            getSourceRenderSize().height = 11;
            System.out.println(sourceRenderSize.width + " " + sourceRenderSize.height);
        }
    }

    static final class WriterParams extends ImageWriteParam {
        void probe() {
            canWriteTiles = canOffsetTiles = canWriteCompressed = canWriteProgressive = true;
            System.out.println(tilingMode + " " + compressionMode + " " + progressiveMode
                    + " " + compressionQuality + " " + (locale == null));
            preferredTileSizes = new Dimension[] {new Dimension(2, 2), new Dimension(8, 8)};
            getPreferredTileSizes()[0].width = 9;
            setTilingMode(MODE_EXPLICIT);
            setTiling(3, 4, -1, 2);
            System.out.println(tilingSet + " " + tileWidth + " " + tileHeight + " "
                    + tileGridXOffset + " " + tileGridYOffset + " " + getTileGridXOffset());
            try {
                setTiling(10, 2, 0, 0);
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage());
            }
            unsetTiling();
            System.out.println(tilingSet);
            compressionTypes = new String[] {"custom"};
            getCompressionTypes()[0] = "changed";
            setCompressionMode(MODE_EXPLICIT);
            setCompressionType("custom");
            setCompressionQuality(0.25f);
            System.out.println(compressionType + " " + compressionQuality);
        }
    }

    public static void main(String[] args) {
        new ReaderParams().probe();
        new WriterParams().probe();
        ImageReadParam base = new ImageReadParam();
        common(base);
        System.out.println(base.getSourceMaxProgressivePass());
        base.setSourceProgressivePasses(4, 5);
        System.out.println(base.getSourceMinProgressivePass() + " "
                + base.getSourceNumProgressivePasses() + " " + base.getSourceMaxProgressivePass());
        try {
            base.setSourceProgressivePasses(Integer.MAX_VALUE, 2);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        base.setDestinationBands(new int[] {0, 3});
        System.out.println(Arrays.toString(base.getDestinationBands()));
        BufferedImage dest = new BufferedImage(2, 1, BufferedImage.TYPE_INT_RGB);
        base.setDestination(dest);
        System.out.println(base.getDestination() == dest);
        base.setDestinationType(null);
        System.out.println(base.getDestination() == null);
        ImageWriteParam generic = new ImageWriteParam(null);
        System.out.println(generic.canWriteProgressive() + " " + generic.canWriteCompressed());
        try {
            generic.getCompressionMode();
        } catch (UnsupportedOperationException ex) {
            System.out.println(ex.getMessage());
        }
        BMPImageWriteParam bmp = new BMPImageWriteParam();
        bmp.setTopDown(true);
        System.out.println(bmp.isTopDown());
        write(bmp);
        JPEGImageWriteParam jpg = new JPEGImageWriteParam(Locale.ENGLISH);
        write(jpg);
        System.out.println(jpg.getProgressiveMode());
        jpg.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
        try {
            jpg.setProgressiveMode(ImageWriteParam.MODE_EXPLICIT);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(jpg.getProgressiveMode());
        jpg.setOptimizeHuffmanTables(true);
        System.out.println(jpg.getOptimizeHuffmanTables());
        JPEGImageReadParam read = new JPEGImageReadParam();
        JPEGQTable[] q = {JPEGQTable.K1Luminance};
        JPEGHuffmanTable[] dc = {JPEGHuffmanTable.StdDCLuminance};
        JPEGHuffmanTable[] ac = {JPEGHuffmanTable.StdACLuminance};
        jpg.setEncodeTables(q, dc, ac);
        read.setDecodeTables(q, dc, ac);
        q[0] = null;
        jpg.getDCHuffmanTables()[0] = null;
        System.out.println(read.getQTables()[0] == JPEGQTable.K1Luminance);
        System.out.println(jpg.getDCHuffmanTables()[0] == dc[0]);
        try {
            read.setDecodeTables(q, dc, new JPEGHuffmanTable[2]);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(read.areTablesSet() + " " + jpg.areTablesSet());
        jpg.unsetEncodeTables();
        read.unsetDecodeTables();
        System.out.println(read.areTablesSet() + " " + jpg.areTablesSet());
    }
}
