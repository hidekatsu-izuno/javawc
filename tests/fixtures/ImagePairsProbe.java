import java.util.Iterator;
import java.util.Locale;
import javax.imageio.*;
import javax.imageio.spi.*;

public class ImagePairsProbe {
    public static class Bridge extends ImageTranscoderSpi {
        private final String readerName;
        private final String writerName;
        private final ImageWriter writer;
        int created, checks;

        Bridge(ImageReader reader, ImageWriter writer) {
            super("probe", "1");
            this.readerName = reader.getOriginatingProvider().getClass().getName();
            this.writerName = writer.getOriginatingProvider().getClass().getName();
            this.writer = writer;
        }

        public String getReaderServiceProviderName() { checks++; return readerName; }
        public String getWriterServiceProviderName() { return writerName; }
        public ImageTranscoder createTranscoderInstance() { created++; return writer; }
        public String getDescription(Locale locale) { return "probe"; }
    }

    public static void main(String[] args) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        ImageWriter writer = ImageIO.getImageWriter(reader);
        ImageReader paired = ImageIO.getImageReader(writer);
        System.out.println("png".equalsIgnoreCase(writer.getOriginatingProvider().getFormatNames()[0]));
        System.out.println("png".equalsIgnoreCase(paired.getFormatName()));
        System.out.println(ImageIO.getImageTranscoders(reader, writer).hasNext());

        IIORegistry registry = IIORegistry.getDefaultInstance();
        Bridge bridge = new Bridge(reader, writer);
        registry.registerServiceProvider(bridge);
        ImageWriter other = ImageIO.getImageWritersByFormatName("jpeg").next();
        System.out.println(ImageIO.getImageTranscoders(reader, other).hasNext());
        Iterator<ImageTranscoder> matches = ImageIO.getImageTranscoders(paired, writer);
        System.out.println(matches.hasNext());
        System.out.println(bridge.created);
        System.out.println(matches.next() == writer);
        System.out.println(bridge.created);
        System.out.println(matches.hasNext());
        Bridge second = new Bridge(reader, writer) {};
        registry.registerServiceProvider(second);
        registry.setOrdering(ImageTranscoderSpi.class, bridge, second);
        bridge.checks = 0;
        Iterator<ImageTranscoder> ordered = ImageIO.getImageTranscoders(reader, writer);
        System.out.println("first " + bridge.checks + "/" + second.checks);
        System.out.println(ordered.hasNext() && ordered.hasNext());
        System.out.println("before " + second.checks + "/" + second.created);
        ordered.next();
        System.out.println("advance " + second.checks + "/" + second.created);
        ordered.next();
        System.out.println("done " + ordered.hasNext() + "/" + second.created);
        try { ordered.next(); }
        catch (java.util.NoSuchElementException expected) { System.out.println("exhausted"); }
        try { ordered.remove(); }
        catch (UnsupportedOperationException expected) { System.out.println("remove " + expected.getMessage()); }
        registry.deregisterServiceProvider(second);
        registry.deregisterServiceProvider(bridge);
        System.out.println(ImageIO.getImageTranscoders(reader, writer).hasNext());

        try { ImageIO.getImageReader(null); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try { ImageIO.getImageWriter(null); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try { ImageIO.getImageTranscoders(reader, null); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
    }
}
