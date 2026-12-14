import java.awt.image.BufferedImage;
import java.util.Iterator;
import java.util.Locale;
import javax.imageio.IIOImage;
import javax.imageio.ImageReadParam;
import javax.imageio.ImageTypeSpecifier;
import javax.imageio.ImageWriteParam;
import javax.imageio.metadata.IIOMetadata;
import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.ImageTypeSpecifier;
import javax.imageio.ImageWriter;
import javax.imageio.spi.IIORegistry;
import javax.imageio.spi.ImageReaderSpi;
import javax.imageio.spi.ImageWriterSpi;
import javax.imageio.stream.ImageInputStream;
import javax.imageio.stream.ImageOutputStream;

public class ImagePluginProbe {
    public static class Reader extends ImageReaderSpi {
        public Reader() {
            super("Probe", "1", new String[]{"probe", "PROBE", "png"},
                    new String[]{"prb"}, new String[]{"image/x-probe"}, "Reader",
                    new Class<?>[]{ImageInputStream.class}, null,
                    false, null, null, null, null, false, null, null, null, null);
        }
        public String getDescription(Locale locale) { return "Probe reader"; }
        public boolean canDecodeInput(Object in) { return false; }
        public ImageReader createReaderInstance(Object extension) { return new Decoder(this); }
    }

    static class Decoder extends ImageReader {
        Decoder(Reader provider) { super(provider); }
        public int getNumImages(boolean search) { return 1; }
        public int getWidth(int index) { return 2; }
        public int getHeight(int index) { return 1; }
        public Iterator<ImageTypeSpecifier> getImageTypes(int index) {
            throw new UnsupportedOperationException();
        }
        public IIOMetadata getStreamMetadata() { return null; }
        public IIOMetadata getImageMetadata(int index) { return null; }
        public BufferedImage read(int index, ImageReadParam params) {
            System.out.println("read " + index + " " + (params == null));
            return new BufferedImage(getWidth(index), getHeight(index), BufferedImage.TYPE_INT_RGB);
        }
    }

    public static class Writer extends ImageWriterSpi {
        public Writer() {
            super("Probe", "1", new String[]{"writeProbe", "png"},
                    null, new String[]{"image/x-probe"}, "Writer",
                    new Class<?>[]{ImageOutputStream.class}, null,
                    false, null, null, null, null, false, null, null, null, null);
        }
        public String getDescription(Locale locale) { return "Probe writer"; }
        public boolean canEncodeImage(ImageTypeSpecifier type) { return true; }
        public ImageWriter createWriterInstance(Object extension) { return new Encoder(this); }
    }

    static class Encoder extends ImageWriter {
        IIOImage last;
        Encoder(Writer provider) { super(provider); }
        public IIOMetadata getDefaultImageMetadata(ImageTypeSpecifier type, ImageWriteParam params) { return null; }
        public IIOMetadata getDefaultStreamMetadata(ImageWriteParam params) { return null; }
        public IIOMetadata convertImageMetadata(IIOMetadata m, ImageTypeSpecifier type, ImageWriteParam params) { return null; }
        public IIOMetadata convertStreamMetadata(IIOMetadata m, ImageWriteParam params) { return null; }
        public void write(IIOMetadata metadata, IIOImage image, ImageWriteParam params) {
            last = image;
            System.out.println("write " + (metadata == null) + " " + (params == null));
        }
    }

    private static int count(String[] names, String expected) {
        int result = 0;
        for (String name : names) if (expected.equals(name)) result++;
        return result;
    }
    private static int writerSuffixes() {
        try { return count(ImageIO.getWriterFileSuffixes(), "prb"); }
        catch (NullPointerException legacy) { return -1; }
    }
    private static void check() {
        String[] names = ImageIO.getReaderFormatNames();
        System.out.println("reader " + count(names, "probe") + count(names, "PROBE")
                + count(names, "png") + count(names, "writeProbe")
                + count(ImageIO.getReaderFileSuffixes(), "prb")
                + count(ImageIO.getReaderMIMETypes(), "image/x-probe"));
        names = ImageIO.getWriterFormatNames();
        System.out.println("writer " + count(names, "writeProbe") + count(names, "probe")
                + count(names, "png") + writerSuffixes()
                + count(ImageIO.getWriterMIMETypes(), "image/x-probe"));
    }
    public static void main(String[] args) throws Exception {
        check();
        exerciseRegistry();
    }
    // Link the format queries before getDefaultInstance to test late discovery.
    private static void exerciseRegistry() throws Exception {
        IIORegistry registry = IIORegistry.getDefaultInstance();
        Reader reader = new Reader();
        Writer writer = new Writer();
        registry.registerServiceProvider(reader);
        registry.registerServiceProvider(writer);
        check();
        ImageReader decoder = reader.createReaderInstance();
        System.out.println(decoder.getFormatName());
        BufferedImage image = decoder.read(0);
        Encoder encoder = (Encoder) writer.createWriterInstance();
        System.out.println(decoder.getOriginatingProvider() == reader);
        System.out.println(encoder.getOriginatingProvider() == writer);
        encoder.write(image);
        System.out.println(encoder.last.getRenderedImage() == image);
        IIOImage wrapped = new IIOImage(image, null, null);
        encoder.write(wrapped);
        System.out.println(encoder.last == wrapped);
        registry.deregisterServiceProvider(reader);
        registry.deregisterServiceProvider(writer);
        check();
        ImageIO.scanForPlugins();
        check();
    }
}
