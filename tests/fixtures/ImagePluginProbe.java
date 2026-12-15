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
        public boolean canDecodeInput(Object in) throws java.io.IOException {
            return in instanceof ImageInputStream && ((ImageInputStream) in).read() == 42;
        }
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
        public BufferedImage read(int index, ImageReadParam params) throws java.io.IOException {
            if (getInput() != null) {
                System.out.println("input " + ((ImageInputStream)getInput()).read() + "/"
                        + isSeekForwardOnly() + "/" + isIgnoringMetadata());
            }
            System.out.println("read " + index + " " + (params == null));
            return new BufferedImage(getWidth(index), getHeight(index), BufferedImage.TYPE_INT_RGB);
        }
    }

    public static class Writer extends ImageWriterSpi {
        int instances;
        public Writer() {
            super("Probe", "1", new String[]{"writeProbe", "png"},
                    null, new String[]{"image/x-probe"}, "Writer",
                    new Class<?>[]{ImageOutputStream.class}, null,
                    false, null, null, null, null, false, null, null, null, null);
        }
        public String getDescription(Locale locale) { return "Probe writer"; }
        public boolean canEncodeImage(ImageTypeSpecifier type) { return !type.getColorModel().hasAlpha(); }
        public ImageWriter createWriterInstance(Object extension) { instances++; return new Encoder(this); }
    }

    static class Encoder extends ImageWriter {
        IIOImage last;
        Encoder(Writer provider) { super(provider); }
        public IIOMetadata getDefaultImageMetadata(ImageTypeSpecifier type, ImageWriteParam params) { return null; }
        public IIOMetadata getDefaultStreamMetadata(ImageWriteParam params) { return null; }
        public IIOMetadata convertImageMetadata(IIOMetadata m, ImageTypeSpecifier type, ImageWriteParam params) { return null; }
        public IIOMetadata convertStreamMetadata(IIOMetadata m, ImageWriteParam params) { return null; }
        public void write(IIOMetadata metadata, IIOImage image, ImageWriteParam params) throws java.io.IOException {
            if (getOutput() != null) {
                ((ImageOutputStream)getOutput()).write(new byte[]{42, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15});
            }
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
        System.out.println(ImageIO.getImageReadersBySuffix("PRB").next().getOriginatingProvider() == reader);
        System.out.println(ImageIO.getImageReadersByMIMEType("image/X-probe").next().getOriginatingProvider() == reader);
        try (ImageInputStream in = new javax.imageio.stream.MemoryCacheImageInputStream(
                new java.io.ByteArrayInputStream(new byte[]{1, 42, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}))) {
            in.seek(1);
            Iterator<ImageReader> selectedReader = ImageIO.getImageReaders(in);
            System.out.println(selectedReader.next().getOriginatingProvider() == reader);
            System.out.println(in.getStreamPosition() + "/" + in.read());
        }
        ImageReader decoder = ImageIO.getImageReadersByFormatName("PROBE").next();
        System.out.println(decoder.getFormatName());
        BufferedImage image = decoder.read(0);
        java.util.Iterator<ImageWriter> selected = ImageIO.getImageWritersByFormatName("WRITEprobe");
        System.out.println(selected.hasNext() + "/" + writer.instances);
        Encoder encoder = (Encoder) selected.next();
        System.out.println(selected.hasNext() + "/" + writer.instances);
        System.out.println(ImageIO.getImageWritersByMIMEType("IMAGE/x-probe").next().getOriginatingProvider() == writer);
        System.out.println(decoder.getOriginatingProvider() == reader);
        System.out.println(encoder.getOriginatingProvider() == writer);
        encoder.write(image);
        System.out.println(encoder.last.getRenderedImage() == image);
        IIOImage wrapped = new IIOImage(image, null, null);
        encoder.write(wrapped);
        System.out.println(encoder.last == wrapped);
        ImageIO.setUseCache(false);
        ImageTypeSpecifier type = ImageTypeSpecifier.createFromRenderedImage(image);
        System.out.println(type.getBufferedImageType() + "/" + type.getNumBands() + "/"
                + type.getNumComponents() + "/" + type.getBitsPerBand(1));
        System.out.println(ImageIO.getImageWriters(type, "writeProbe").hasNext());
        System.out.println(ImageIO.getImageWriters(type, "WRITEprobe").hasNext());
        for (String format : new String[]{"png", "PNG", "pnG", "jpeg", "bmp", "wbmp"}) {
            System.out.print(format + " ");
            for (int i = 1; i <= 13; i++) {
                ImageTypeSpecifier candidate = ImageTypeSpecifier.createFromBufferedImageType(i);
                System.out.print(ImageIO.getImageWriters(candidate, format).hasNext() ? 1 : 0);
            }
            System.out.println();
        }
        ImageTypeSpecifier alpha = ImageTypeSpecifier.createFromBufferedImageType(BufferedImage.TYPE_INT_ARGB);
        System.out.println(ImageIO.getImageWriters(alpha, "writeProbe").hasNext());
        java.io.ByteArrayOutputStream sink = new java.io.ByteArrayOutputStream();
        System.out.println(ImageIO.write(alpha.createBufferedImage(1, 1), "writeProbe", sink));
        System.out.println(ImageIO.write(image, "writeProbe", sink));
        System.out.println(ImageIO.read(new java.io.ByteArrayInputStream(sink.toByteArray())).getWidth());
        sink.reset();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(sink)) {
            System.out.println(ImageIO.write(image, "writeProbe", out));
            System.out.println(out.getStreamPosition() + "/" + sink.size());
        }
        ImageInputStream input = ImageIO.createImageInputStream(new java.io.ByteArrayInputStream(sink.toByteArray()));
        System.out.println(ImageIO.read(input).getHeight());
        try { input.read(); } catch (java.io.IOException closed) { System.out.println("closed"); }
        registry.deregisterServiceProvider(reader);
        registry.deregisterServiceProvider(writer);
        System.out.println(ImageIO.getImageWritersByFormatName("writeProbe").hasNext());
        System.out.println(ImageIO.getImageReadersByFormatName("probe").hasNext());
        check();
        ImageIO.scanForPlugins();
        check();
    }
}
