import java.io.File;
import java.io.FileFilter;
import java.io.FilenameFilter;
import java.util.Arrays;

public final class FileFiltersProbe {
    static String names(String[] values) {
        if (values == null) return "null";
        Arrays.sort(values);
        return Arrays.toString(values);
    }

    static String paths(File[] files) {
        if (files == null) return "null";
        String[] values = new String[files.length];
        for (int i = 0; i < files.length; i++) values[i] = files[i].getPath();
        return names(values);
    }

    static final class Text implements FilenameFilter {
        final File directory;
        int calls;
        Text(File directory) { this.directory = directory; }
        public boolean accept(File parent, String name) {
            if (directory != parent) throw new IllegalArgumentException("wrong parent");
            calls++;
            return name.endsWith(".txt");
        }
    }

    static final class Pick implements FileFilter {
        File chosen;
        int calls;
        public boolean accept(File file) {
            calls++;
            if (!"beta.bin".equals(file.getName())) return false;
            chosen = file;
            return true;
        }
    }

    public static void main(String[] args) {
        File dir = new File("files");
        Text text = new Text(dir);
        System.out.println(names(dir.list(text)));
        System.out.println(paths(dir.listFiles(text)));
        System.out.println(text.calls);
        Pick pick = new Pick();
        File[] selected = dir.listFiles(pick);
        System.out.println(paths(selected));
        System.out.println(pick.calls);
        System.out.println(selected[0] == pick.chosen);
        System.out.println(paths(dir.listFiles(File::isDirectory)));
        String prefix = "al";
        System.out.println(names(dir.list((parent, name) -> name.startsWith(prefix))));
        System.out.println(paths(dir.listFiles((parent, name) -> name.startsWith("."))));
        System.out.println(paths(dir.listFiles(file -> false)));
        System.out.println(names(dir.list((parent, name) -> false)));
        System.out.println(paths(dir.listFiles((FileFilter) null)));
        System.out.println(paths(dir.listFiles((FilenameFilter) null)));
        System.out.println(names(dir.list(null)));
        System.out.println(paths(new File(dir, "empty").listFiles(pick)));
        System.out.println(paths(new File(dir, "missing").listFiles(pick)));
        System.out.println(names(new File(dir, "alpha.txt").list(text)));
        System.out.println(text.calls + ":" + pick.calls);
        try {
            dir.listFiles(file -> { throw new IllegalStateException("aborted"); });
        } catch (IllegalStateException expected) {
            System.out.println(expected);
        }
        System.out.println(paths(new File("").listFiles()));
        System.out.println(paths(new File("").listFiles(file -> true)));
    }
}
