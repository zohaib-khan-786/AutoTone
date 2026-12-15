/*
 * jversion.h
 *
 * This file is part of the Independent JPEG Group's software:
 * Copyright (C) 1991-2020, Thomas G. Lane, Guido Vollbeding.
 * libjpeg-turbo Modifications:
 * Copyright (C) 2010, 2012-2023, D. R. Commander.
 * For conditions of distribution and use, see the accompanying README.ijg
 * file.
 *
 * Autotone: upstream generates this file from jversion.h.in with CMake. We do
 * not run CMake, and our build is pinned to JPEG_LIB_VERSION 62, so the
 * generated content is fixed. Keep it in sync when libjpeg-turbo is upgraded.
 */

#ifndef JVERSION_H
#define JVERSION_H

#define JVERSION "6b  27-Mar-1998"

#define JCOPYRIGHT                                                             \
  "Copyright (C) 2009-2023 D. R. Commander\n"                                  \
  "Copyright (C) 2015, 2020 Google, Inc.\n"                                    \
  "Copyright (C) 2019-2020 Arm Limited\n"                                      \
  "Copyright (C) 2015-2016, 2018 Matthieu Darbois\n"                           \
  "Copyright (C) 2011-2016 Siarhei Siamashka\n"                                \
  "Copyright (C) 2015 Intel Corporation\n"                                     \
  "Copyright (C) 2013-2014 Linaro Limited\n"                                   \
  "Copyright (C) 2013-2014 MIPS Technologies, Inc.\n"                          \
  "Copyright (C) 2009, 2012 Pierre Ossman for Cendio AB\n"                     \
  "Copyright (C) 2009-2011 Nokia Corporation and/or its subsidiary(-ies)\n"     \
  "Copyright (C) 1999-2006 MIYASAKA Masaru\n"                                  \
  "Copyright (C) 1991-2020 Thomas G. Lane, Guido Vollbeding"

#define JCOPYRIGHT_SHORT                                                       \
  "Copyright (C) 2009-2023 The libjpeg-turbo Project and many others"

#endif /* JVERSION_H */
