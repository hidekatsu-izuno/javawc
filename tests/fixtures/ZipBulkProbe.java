import java.util.zip.*;
import java.util.jar.*;
import java.io.*;
@SuppressWarnings("removal")
public class ZipBulkProbe {
    public static void main(String[] args) throws Exception {
        try { throw new JarException("jar"); } catch (ZipException e) { System.out.println(e.getMessage()); }
        try { throw new ZipError("zip"); } catch (InternalError e) { System.out.println(e.getMessage()); }
        for (Class<?> cls : new Class<?>[]{ZipFile.class, JarFile.class, GZIPInputStream.class, ZipOutputStream.class}) {
            for (String name : new String[]{"OPEN_READ","OPEN_DELETE","GZIP_MAGIC","STORED","DEFLATED","MANIFEST_NAME"}) {
                try { System.out.println(cls.getField(name).get(null)); } catch (NoSuchFieldException ignored) {}
            }
        }
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        try (ZipOutputStream z = new ZipOutputStream(data)) {
            for (String name : new String[]{"first","second","third"}) {
                z.putNextEntry(new ZipEntry(name));
                z.write(name.getBytes("UTF-8"));
                z.closeEntry();
            }
        }
        try (ZipInputStream z = new ZipInputStream(new ByteArrayInputStream(data.toByteArray()))) {
            z.getNextEntry();
            byte[] b = new byte[3];
            System.out.println(z.readNBytes(b,1,2));
            z.skipNBytes(1);
            System.out.println(new String(z.readNBytes(100),"UTF-8"));
            System.out.println(z.read());
            z.getNextEntry();
            System.out.println(new String(z.readAllBytes(),"UTF-8"));
            z.getNextEntry();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            System.out.println(z.transferTo(out));
            System.out.println(out.toString("UTF-8"));
            System.out.println(z.getNextEntry()==null);
        }
        try (FileOutputStream out = new FileOutputStream("bulk.zip")) { data.writeTo(out); }
        ZipFile file = new ZipFile("bulk.zip");
        String expected = file.getName()+"@"+Integer.toHexString(System.identityHashCode(file));
        System.out.println(expected.equals(file.toString()));
        file.close();
        System.out.println(expected.equals(file.toString()));
    }
}
