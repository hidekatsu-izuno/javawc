import java.io.File;
import java.io.IOException;
import java.io.Serializable;

public final class FileProbe {
    public static void main(String[] args) throws IOException {
        File file = new File("data///n.txt///");
        System.out.println(File.separator + File.separatorChar + File.pathSeparator + File.pathSeparatorChar);
        System.out.println(file.getPath());
        System.out.println(file.getParentFile().getPath() + ":" + file.getName());
        System.out.println(file.toString() + ":" + file.isAbsolute());
        System.out.println(file.getAbsoluteFile().isAbsolute() + ":" + new File(file.getAbsolutePath()).isAbsolute());
        System.out.println(new File("", "child=/").getPath());
        System.out.println(new File(new File("/base"), "/nested//file").getPath());
        System.out.println(new File((File) null, "./relative").getPath());
        System.out.println(new File((String) null, "./relative").getPath());
        System.out.println(new File("/").getName().isEmpty() && new File("/").getParentFile() == null);
        System.out.println(new File("not-real/.hidden").isHidden());
        System.out.println(new File("a\0").exists());
        System.out.println(new File("").exists());
        File first = new File("𝔘/\ud800");
        File equal = new File("𝔘//\ud800");
        System.out.println(first.getName().charAt(0) + ":" + first.equals(equal) + ":" + (first.hashCode() == equal.hashCode()));
        Comparable<File> comparable = first;
        System.out.println(comparable.compareTo(equal) + ":" + (comparable.compareTo(file) > 0));
        System.out.println(file instanceof Serializable);
        System.out.println(File.listRoots()[0].getPath());
        File base = new File("data");
        File directory = new File(base, "more/nested");
        System.out.println(base.mkdir() + ":" + directory.mkdirs() + ":" + directory.mkdirs());
        System.out.println(file.createNewFile() + ":" + file.createNewFile());
        System.out.println(file.isFile() + ":" + file.canRead() + ":" + file.length());
        System.out.println(file.setLastModified(1700000000123L) + ":" + file.lastModified());
        File renamed = new File(base, "new.txt");
        System.out.println(file.renameTo(renamed) + ":" + file.exists() + ":" + renamed.exists());
        int files = 0, directories = 0;
        for (File entry : base.listFiles()) {
            if (entry.isFile()) files++;
            if (entry.isDirectory()) directories++;
        }
        System.out.println(base.list().length + ":" + files + ":" + directories + ":" + (renamed.list() == null));
        System.out.println(base.delete() + ":" + renamed.delete() + ":" + directory.delete() + ":" + directory.getParentFile().delete() + ":" + base.delete());
        try {
            new File("a\0").createNewFile();
        } catch (IOException expected) {
            System.out.println("invalid creation rejected");
        }
        try {
            new File((String) null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
    }
}
