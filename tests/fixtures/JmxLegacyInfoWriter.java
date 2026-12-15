import java.io.*;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import javax.management.*;
import javax.management.openmbean.*;

// Runs only on the reference JVM. Create both forms without requiring a JDK 5 installation.
public class JmxLegacyInfoWriter {
    public static void main(String[] args) throws Exception {
        OpenMBeanAttributeInfoSupport mode = new OpenMBeanAttributeInfoSupport(
                "mode", "mode", SimpleType.STRING, true, true, false, "A", new String[]{"A", "B"});
        OpenMBeanParameterInfoSupport size = new OpenMBeanParameterInfoSupport(
                "size", "size", SimpleType.INTEGER, 3, 1, 5);
        OpenMBeanOperationInfoSupport resize = new OpenMBeanOperationInfoSupport(
                "resize", "resize", new OpenMBeanParameterInfo[]{size}, SimpleType.VOID, 1);
        Field descriptor = MBeanFeatureInfo.class.getDeclaredField("descriptor");
        descriptor.setAccessible(true);
        boolean legacy = args[0].equals("legacy");
        for (Object value : new Object[]{mode, size, resize}) {
            descriptor.set(value, legacy ? null : ImmutableDescriptor.EMPTY_DESCRIPTOR);
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(mode);
            out.writeObject(resize);
            out.writeObject(size);
            out.writeObject(mode);
        }
        byte[] data = bytes.toByteArray();
        if (legacy) {
            // Remove SC_WRITE_METHOD and the three optional null-descriptor blocks.
            // None of these blocks allocate stream handles.
            String stream = new String(data, StandardCharsets.ISO_8859_1);
            String name = MBeanFeatureInfo.class.getName();
            int at = stream.indexOf(name);
            int flags = at + name.length() + Long.BYTES;
            if (at < 0 || stream.charAt(flags) != 3) throw new AssertionError();
            stream = stream.substring(0, flags) + (char) 2 + stream.substring(flags + 1);
            String block = new String(new char[]{0x77, 1, 0, 0x70, 0x78});
            String old = stream.replace(block, "");
            if (old.length() != stream.length() - 3 * block.length()) throw new AssertionError();
            data = old.getBytes(StandardCharsets.ISO_8859_1);
        }
        System.out.println(Base64.getEncoder().encodeToString(data));
    }
}
