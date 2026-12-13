package nativeprobe;

public class NativeAccessProbe {
    public static void main(String[] args) {
        System.out.println("caller " + NativeAccessProbe.class.getModule().isNativeAccessEnabled());
        System.out.println("unnamed " + ClassLoader.getSystemClassLoader().getUnnamedModule().isNativeAccessEnabled());
        for (Module module : ModuleLayer.boot().modules()) {
            System.out.println(module.getName() + " " + module.isNativeAccessEnabled());
        }
    }
}
