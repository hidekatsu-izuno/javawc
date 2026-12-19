import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import java.util.Iterator;
import javax.imageio.*;
import javax.imageio.spi.*;
import javax.imageio.stream.ImageInputStream;

public class ImageCodecOrderProbe {
    static final byte[] PNG = java.util.Base64.getDecoder().decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4XmMQMglLT3UGAAURAawAq4kYAAAAAElFTkSuQmCC");

    static class Reader extends ImagePluginProbe.Reader {
        public String[] getFileSuffixes() { return new String[]{"png"}; }
        public String[] getMIMETypes() { return new String[]{"image/png"}; }
        public boolean canDecodeInput(Object input) throws java.io.IOException {
            return input instanceof ImageInputStream && ((ImageInputStream)input).read() == 137;
        }
    }

    static class Writer extends ImagePluginProbe.Writer {
        public String[] getFileSuffixes() { return new String[]{"png"}; }
        public String[] getMIMETypes() { return new String[]{"image/png"}; }
    }

    static void providers(Iterator<?> codecs) {
        while (codecs.hasNext()) {
            Object codec = codecs.next();
            Object spi = codec instanceof ImageReader
                ? ((ImageReader)codec).getOriginatingProvider()
                : ((ImageWriter)codec).getOriginatingProvider();
            System.out.print(spi instanceof Reader || spi instanceof Writer ? "A" : "B");
        }
        System.out.println();
    }

    static void order() throws Exception {
        providers(ImageIO.getImageReadersByFormatName("png"));
        providers(ImageIO.getImageReadersByMIMEType("image/png"));
        providers(ImageIO.getImageReadersBySuffix("png"));
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(PNG))) {
            providers(ImageIO.getImageReaders(in));
            System.out.println(in.getStreamPosition());
        }
        providers(ImageIO.getImageWritersByFormatName("png"));
        providers(ImageIO.getImageWritersByMIMEType("image/png"));
        providers(ImageIO.getImageWritersBySuffix("png"));
        providers(ImageIO.getImageWriters(ImageTypeSpecifier.createFromBufferedImageType(1), "png"));
        BufferedImage image = ImageIO.read(new ByteArrayInputStream(PNG));
        System.out.println("read " + image.getRGB(0, 0));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        System.out.println(ImageIO.write(image, "png", out) + " " + (out.toByteArray()[0] & 255));
    }

    static void describe(ImageReaderWriterSpi spi) {
        System.out.println(spi.getClass().getName() + " " + Arrays.toString(spi.getFormatNames())
            + " " + Arrays.toString(spi.getFileSuffixes()) + " " + Arrays.toString(spi.getMIMETypes())
            + " " + spi.getDescription(null) + " " + spi.getNativeImageMetadataFormatName()
            + " " + spi.getNativeStreamMetadataFormatName() + " " + spi.isStandardStreamMetadataFormatSupported()
            + " " + spi.isStandardImageMetadataFormatSupported());
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (String name : new String[]{"png", "gif", "jpeg", "bmp", "wbmp", "tiff"}) {
            Iterator<ImageReader> readers = ImageIO.getImageReadersByFormatName(name);
            if (!readers.hasNext()) continue;
            ImageReader r = readers.next();
            ImageWriter w = ImageIO.getImageWritersByFormatName(name).next();
            describe(r.getOriginatingProvider());
            describe(w.getOriginatingProvider());
            System.out.println(r.getOriginatingProvider().isOwnReader(r) + " "
                    + w.getOriginatingProvider().isOwnWriter(w));
        }
        ImageReaderSpi br = ImageIO.getImageReadersByFormatName("png").next().getOriginatingProvider();
        ImageWriterSpi bw = ImageIO.getImageWritersByFormatName("png").next().getOriginatingProvider();
        IIORegistry registry = IIORegistry.getDefaultInstance();
        System.out.println(registry.contains(br) + " " + registry.contains(bw));
        Reader reader = new Reader();
        Writer writer = new Writer();
        registry.registerServiceProvider(reader);
        registry.registerServiceProvider(writer);
        registry.setOrdering(ImageReaderSpi.class, reader, br);
        registry.setOrdering(ImageWriterSpi.class, writer, bw);
        order();
        registry.setOrdering(ImageReaderSpi.class, br, reader);
        registry.setOrdering(ImageWriterSpi.class, bw, writer);
        order();
        registry.deregisterServiceProvider(br);
        registry.deregisterServiceProvider(bw);
        order();
        registry.deregisterServiceProvider(reader);
        registry.deregisterServiceProvider(writer);
        System.out.println(ImageIO.getImageReadersByFormatName("png").hasNext()
            + " " + ImageIO.getImageWritersByFormatName("png").hasNext());
        System.out.println(Arrays.asList(ImageIO.getReaderFormatNames()).contains("png")
            + " " + Arrays.asList(ImageIO.getWriterFormatNames()).contains("png"));
        registry.registerServiceProvider(br);
        registry.registerServiceProvider(bw);
        order();
    }
}
