/*
 * jversion.h
 *
 * This file was part of the Independent JPEG Group's software:
 * Copyright (C) 1991-2020, Thomas G. Lane, Guido Vollbeding.
 * libjpeg-turbo Modifications:
 * Copyright (C) 2010, 2012-2026, D. R. Commander.
 * For conditions of distribution and use, see the accompanying README.ijg
 * file.
 *
 * Autotone: upstream generates this file from jversion.h.in with CMake. We do
 * not run CMake, and our build is pinned to JPEG_LIB_VERSION 62, so the
 * generated content is fixed. Keep it in sync when libjpeg-turbo is upgraded.
 */

#ifndef JVERSION_H
#define JVERSION_H

#if JPEG_LIB_VERSION >= 80

#define JVERSION        "8d  15-Jan-2012"

#elif JPEG_LIB_VERSION >= 70

#define JVERSION        "7  27-Jun-2009"

#else

#define JVERSION        "6b  27-Mar-1998"

#endif

#define JCOPYRIGHT \
  "Copyright (C) 2026 The libjpeg-turbo Project and many others"

#endif
