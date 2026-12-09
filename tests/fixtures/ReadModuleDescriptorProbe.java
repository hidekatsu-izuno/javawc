import java.io.InputStream;
import java.lang.module.InvalidModuleDescriptorException;
import java.lang.module.ModuleDescriptor;
import java.nio.ByteBuffer;

public class ReadModuleDescriptorProbe {
    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream descriptor = Object.class.getResourceAsStream("/module-info.class")) {
            bytes = descriptor.readAllBytes();
        }
        ByteBuffer buffer = ByteBuffer.allocateDirect(bytes.length + 2);
        buffer.put((byte) 13).put(bytes).put((byte) 19).flip();
        ByteBuffer input = buffer.asReadOnlyBuffer().position(1);
        ModuleDescriptor descriptor = ModuleDescriptor.read(input, () -> {
            throw new AssertionError("java.base already declares its packages");
        });
        System.out.println(descriptor.name());
        System.out.println(descriptor.packages().contains("java.lang"));
        System.out.println(descriptor.rawVersion().isPresent());
        System.out.println(descriptor.version().isPresent());
        System.out.println(descriptor.requires().isEmpty());
        boolean exportsJavaLang = false;
        for (ModuleDescriptor.Exports export : descriptor.exports()) {
            if (export.source().equals("java.lang")) {
                exportsJavaLang = !export.isQualified();
                break;
            }
        }
        System.out.println(exportsJavaLang);
        System.out.println(input.position() == bytes.length + 1);
        System.out.println(input.get() == 19);
        try {
            ModuleDescriptor.read(ByteBuffer.wrap(new byte[] {1, 2, 3}));
            System.out.println(false);
        } catch (InvalidModuleDescriptorException expected) {
            System.out.println(true);
        }
    }
}
