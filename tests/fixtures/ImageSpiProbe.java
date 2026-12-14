import java.io.*;
import java.util.*;
import javax.imageio.spi.*;
import javax.imageio.stream.*;
import javax.imageio.ImageIO;

@SuppressWarnings("deprecation")
public class ImageSpiProbe {
    static class Provider extends ImageInputStreamSpi {
        Provider(String vendor) { super(vendor, "2.1", byte[].class); }
        public String getDescription(Locale locale) { return "memory"; }
        public ImageInputStream createInputStreamInstance(Object value, boolean cache, File dir) {
            return new MemoryCacheImageInputStream(new ByteArrayInputStream((byte[]) value));
        }
        public void onRegistration(ServiceRegistry reg, Class<?> type) {
            System.out.println("register " + getVendorName());
        }
        public void onDeregistration(ServiceRegistry reg, Class<?> type) {
            System.out.println("remove " + getVendorName());
        }
    }
    static class Other extends Provider {
        Other() { super("other"); }
    }
    public static void main(String[] args) throws Exception {
        Class<ImageInputStreamSpi> type = ImageInputStreamSpi.class;
        ServiceRegistry reg = new ServiceRegistry(Collections.<Class<?>>singletonList(type).iterator());
        Provider one = new Provider("first");
        Provider two = new Provider("second");
        Other other = new Other();
        System.out.println(reg.registerServiceProvider(one, type));
        System.out.println(reg.registerServiceProvider(two, type));
        reg.registerServiceProvider(other);
        System.out.println(reg.contains(one) + " " + reg.contains(two));
        System.out.println(reg.getServiceProviderByClass(Provider.class) == two);
        System.out.println(reg.setOrdering(type, other, two));
        Iterator<ImageInputStreamSpi> it = reg.getServiceProviders(type, true);
        while (it.hasNext()) System.out.println(it.next().getVendorName());
        System.out.println(reg.getServiceProviders(type, p -> p == two, false).next() == two);
        System.out.println(reg.unsetOrdering(type, other, two));
        System.out.println(reg.deregisterServiceProvider(two, type));
        reg.deregisterAll();
        System.out.println(reg.contains(other));
        System.out.println(one.getInputClass() == byte[].class);
        System.out.println(one.getVersion() + " " + one.canUseCacheFile());
        try (ImageInputStream input = one.createInputStreamInstance(new byte[]{20, 35})) {
            System.out.println(input.readUnsignedShort());
        }
        System.out.println(ImageReaderSpi.STANDARD_INPUT_TYPE[0] == ImageInputStream.class);
        System.out.println(ImageWriterSpi.STANDARD_OUTPUT_TYPE[0] == ImageOutputStream.class);
        System.out.println(IIORegistry.getDefaultInstance() == IIORegistry.getDefaultInstance());
        ImageIO.setUseCache(false);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            out.writeInt(123456);
        }
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            System.out.println(in.readInt());
        }
    }
}
