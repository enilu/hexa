# JNA binds these names and fields through reflection/native dispatch.
-keep class uniffi.** { *; }
-keep class com.sun.jna.** { *; }
-dontwarn java.awt.**
-dontwarn javax.swing.**
