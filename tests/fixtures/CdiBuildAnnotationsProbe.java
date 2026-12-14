import jakarta.enterprise.inject.build.compatible.spi.*;

public class CdiBuildAnnotationsProbe implements BuildCompatibleExtension {
    @Enhancement(types = {String.class})
    public void enhance(ClassConfig config) {}

    public static void main(String[] args) throws Exception {
        Enhancement e = CdiBuildAnnotationsProbe.class.getMethod("enhance", ClassConfig.class)
                .getAnnotation(Enhancement.class);
        System.out.println(e.types()[0].getName());
        System.out.println(e.withSubtypes());
        System.out.println(e.withAnnotations().length);
        System.out.println(Discovery.class.isAnnotation());
    }
}
