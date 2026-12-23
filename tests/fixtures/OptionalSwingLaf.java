import java.util.*;
import java.util.jar.*;
import javax.swing.*;
import javax.swing.plaf.basic.BasicLookAndFeel;
import javax.swing.plaf.multi.MultiLookAndFeel;
import javax.swing.plaf.synth.SynthLookAndFeel;

public class OptionalSwingLaf {
    public static void main(String[] args) throws Exception {
        try (JarFile jar = new JarFile(args[0])) {
            for (String path : List.of("javax/swing/plaf/basic/BasicLookAndFeel.class",
                    "javax/swing/plaf/metal/MetalLookAndFeel.class",
                    "javax/swing/plaf/nimbus/NimbusLookAndFeel.class",
                    "javax/swing/plaf/synth/SynthLookAndFeel.class",
                    "javax/swing/plaf/multi/MultiLookAndFeel.class",
                    "com/sun/java/swing/plaf/motif/MotifLookAndFeel.class",
                    "javax/swing/plaf/metal/icons/Error.gif",
                    "com/sun/swing/internal/plaf/metal/resources/metal_ja.class")) {
                if (jar.getEntry(path) == null) throw new AssertionError(path);
            }
            jar.stream().map(JarEntry::getName).forEach(path -> {
                if (path.contains("/plaf/gtk/") || path.contains("/plaf/windows/")
                        || path.startsWith("com/apple/laf/") || path.endsWith(".java"))
                    throw new AssertionError(path);
            });
        }
        List<String> names = new ArrayList<>();
        for (UIManager.LookAndFeelInfo info : UIManager.getInstalledLookAndFeels()) {
            UIManager.setLookAndFeel(info.getClassName());
            if (!(UIManager.getLookAndFeel() instanceof BasicLookAndFeel)
                    || new JButton("OK").getUI() == null) throw new AssertionError(info);
            names.add(info.getName());
        }
        if (!names.equals(List.of("Metal", "Nimbus", "CDE/Motif"))) throw new AssertionError(names);
        if (!UIManager.getSystemLookAndFeelClassName().equals(UIManager.getCrossPlatformLookAndFeelClassName()))
            throw new AssertionError("platform default");
        if (!new SynthLookAndFeel().getID().equals("Synth")
                || !new MultiLookAndFeel().getID().equals("Multiplex")) throw new AssertionError();
        System.out.println("PASS Swing look and feels");
    }
}
